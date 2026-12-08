#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::Client;
use std::error::Error;
use std::process::ExitCode;
use std::time::Duration;

#[path = "common/feedback.rs"]
mod feedback;

#[test]
fn a_line_comment_becomes_feedback_for_an_agent() -> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let running = feedback::start(temporary.path())?;
    let origin = &running.origin;
    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;
    let request = review::WriteLineComment {
        diff_version: 1,
        anchor: Some(review::Anchor {
            path: repository::PLAN_PATH.to_owned(),
            side: review::Side::Head.into(),
            start_line: 17,
            end_line: 17,
        }),
        body: "Explain why the plan changed.".to_owned(),
    };
    let captured = client
        .post(format!("{origin}/api/review-comment"))
        .header("content-type", "application/x-protobuf")
        .body(request.encode_to_vec())
        .send()?;
    assert_eq!(captured.status().as_u16(), 200);
    let captured = review::LineComment::decode(captured.bytes()?)?;
    assert_eq!(captured.quoted_text, "l17 changed\n");
    assert_eq!(captured.anchor, request.anchor);
    let response = client
        .post(format!("{origin}/api/judgment"))
        .header("content-type", "application/x-protobuf")
        .body(
            review::Judgment {
                diff_version: None,
                kind: review::JudgmentKind::FixReviewComments.into(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let completed = running.finish()?;
    assert_eq!(completed.exit, ExitCode::from(10));
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    let markdown = completed.lines.join("\n");
    assert!(markdown.contains("# Fix review comments\n"), "{markdown}");
    assert!(markdown.contains("1 Line comment"), "{markdown}");
    assert!(markdown.contains("notes/plan.md"), "{markdown}");
    assert!(
        markdown.contains("Head lines 17–17 · Diff version 1"),
        "{markdown}"
    );
    assert!(markdown.contains("> l17 changed"), "{markdown}");
    assert!(
        markdown.contains("Explain why the plan changed."),
        "{markdown}"
    );
    Ok(())
}
