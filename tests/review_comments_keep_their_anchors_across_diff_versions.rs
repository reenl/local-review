#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::Client;
use review::{Anchor, ReviewComments, Side, WriteLineComment};
use std::error::Error;
use std::time::{Duration, Instant};

#[test]
fn review_comments_keep_their_anchors_across_diff_versions() -> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    repository::write_file(
        temporary.path(),
        repository::PLAN_PATH,
        "keep\nchange\nremove\n",
    )?;
    repository::commit(&repo, repository::FEATURE, "three lines to review")?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = Client::new();
    for line in 1..=3 {
        let response = client
            .post(format!("{}/api/review-comment", review.origin))
            .header("content-type", "application/x-protobuf")
            .body(
                WriteLineComment {
                    diff_version: 1,
                    anchor: Some(Anchor {
                        path: repository::PLAN_PATH.to_owned(),
                        side: Side::Head.into(),
                        start_line: line,
                        end_line: line,
                    }),
                    body: format!("Review line {line}"),
                }
                .encode_to_vec(),
            )
            .send()?;
        assert_eq!(response.status().as_u16(), 200);
    }
    let before = client
        .get(format!("{}/api/review-comment/1", review.origin))
        .send()?;
    assert_eq!(before.status().as_u16(), 200);
    let before = ReviewComments::decode(before.bytes()?)?;
    repository::write_file(temporary.path(), repository::PLAN_PATH, "keep\nchanged\n")?;
    repository::commit(
        &repo,
        repository::FEATURE,
        "change one line and remove another",
    )?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let after = loop {
        let fetched = client
            .get(format!("{}/api/diff-version/2", review.origin))
            .send()?;
        if fetched.status().as_u16() == 200 {
            let response = client
                .get(format!("{}/api/review-comment/2", review.origin))
                .send()?
                .error_for_status()?;
            break ReviewComments::decode(response.bytes()?)?;
        }
        if Instant::now() >= deadline {
            return Err("no second Diff version".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    for (original, current) in before.line_comments.iter().zip(&after.line_comments) {
        assert_eq!(current.anchor, original.anchor);
        assert_eq!(current.quoted_text, original.quoted_text);
        assert_eq!(current.diff_version, 1);
    }
    assert_eq!(after.line_comments.len(), 3);
    for (item, (outdated, inline)) in
        after
            .line_comments
            .iter()
            .zip([(false, true), (true, true), (true, false)])
    {
        let display = item.display.as_ref().ok_or("missing display")?;
        assert_eq!(display.diff_version, 2);
        assert_eq!(display.outdated, outdated);
        assert_eq!(
            display.anchor.as_ref(),
            if inline { item.anchor.as_ref() } else { None }
        );
    }
    let still_original = client
        .get(format!("{}/api/review-comment/1", review.origin))
        .send()?;
    assert_eq!(ReviewComments::decode(still_original.bytes()?)?, before);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}
