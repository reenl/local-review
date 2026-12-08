#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::Client;
use reqwest::blocking::Response;
use review::Anchor;
use review::Judgment;
use review::JudgmentKind;
use review::LineComment;
use review::ReviewComments;
use review::Side;
use review::WriteLineComment;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

fn post(
    client: &Client,
    origin: &str,
    path: &str,
    message: &impl Message,
) -> Result<Response, reqwest::Error> {
    client
        .post(format!("{origin}/api/{path}"))
        .header("content-type", "application/x-protobuf")
        .body(message.encode_to_vec())
        .send()
}

#[test]
fn review_comments_keep_their_anchors_and_refuse_invalid_coordinates() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let judgment = Judgment {
        diff_version: None,
        kind: JudgmentKind::FixReviewComments.into(),
    };
    assert_eq!(
        post(&client, &review.origin, "judgment", &judgment)?
            .status()
            .as_u16(),
        400
    );
    let request = WriteLineComment {
        diff_version: 1,
        anchor: Some(Anchor {
            path: repository::PLAN_PATH.to_owned(),
            side: Side::Base.into(),
            start_line: 16,
            end_line: 17,
        }),
        body: "Preserve the old plan.".to_owned(),
    };
    for (side, start, end, version, path, body) in [
        (Side::Base, 0, 1, 1, repository::PLAN_PATH, "text"),
        (Side::Base, 17, 16, 1, repository::PLAN_PATH, "text"),
        (Side::Base, 19, 19, 1, repository::PLAN_PATH, "text"),
        (Side::Head, 17, 99, 1, repository::PLAN_PATH, "text"),
        (Side::Unspecified, 17, 17, 1, repository::PLAN_PATH, "text"),
        (Side::Base, 17, 17, 2, repository::PLAN_PATH, "text"),
        (Side::Base, 17, 17, 1, "missing.rs", "text"),
        (Side::Base, 17, 17, 1, repository::PLAN_PATH, " \n "),
    ] {
        let invalid = WriteLineComment {
            diff_version: version,
            anchor: Some(Anchor {
                path: path.to_owned(),
                side: side.into(),
                start_line: start,
                end_line: end,
            }),
            body: body.to_owned(),
        };
        assert_eq!(
            post(&client, &review.origin, "review-comment", &invalid)?
                .status()
                .as_u16(),
            400
        );
    }
    let captured = post(&client, &review.origin, "review-comment", &request)?;
    assert_eq!(captured.status().as_u16(), 200);
    let captured = LineComment::decode(captured.bytes()?)?;
    assert_eq!(captured.quoted_text, "l16\nl17\n");
    repository::write_file(
        temporary.path(),
        repository::PLAN_PATH,
        "all lines changed\n",
    )?;
    repository::commit(
        &repo,
        repository::FEATURE,
        "the agent edits while a Review is open",
    )?;
    let restored = client
        .get(format!("{}/api/review-comment", review.origin))
        .send()?;
    let restored = ReviewComments::decode(restored.bytes()?)?;
    assert_eq!(restored.line_comments, vec![captured]);
    assert_eq!(
        post(&client, &review.origin, "judgment", &judgment)?
            .status()
            .as_u16(),
        200
    );
    assert_eq!(review.wait()?.code(), Some(10));
    Ok(())
}

#[test]
fn another_page_cannot_capture_review_comments_or_take_a_judgment() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = Client::new();
    for path in [
        "review-comment",
        "generic-comment",
        "judgment",
        "review-thread/1/reply",
        "review-thread/1/resolution",
    ] {
        for (content_type, origin) in [
            ("text/plain", review.origin.as_str()),
            ("application/x-protobuf", "https://stranger.example"),
        ] {
            let response = client
                .post(format!("{}/api/{path}", review.origin))
                .header("content-type", content_type)
                .header("origin", origin)
                .body(Vec::new())
                .send()?;
            assert_eq!(response.status().as_u16(), 403);
        }
        let response = client
            .post(format!("{}/api/{path}", review.origin))
            .header("content-type", "application/x-protobuf")
            .body(vec![255])
            .send()?;
        assert_eq!(response.status().as_u16(), 400);
    }
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
