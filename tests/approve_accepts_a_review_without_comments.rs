#[path = "common/feedback.rs"]
mod feedback;
#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::Client;
use review::Judgment;
use review::JudgmentKind;
use std::error::Error;
use std::process::ExitCode;

#[test]
fn approve_accepts_a_review_without_comments_or_a_remote() -> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let running = feedback::start(temporary.path())?;
    let response = Client::new()
        .post(format!("{}/api/judgment", running.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            Judgment {
                diff_version: None,
                kind: JudgmentKind::Approve.into(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let completed = running.finish()?;
    assert_eq!(completed.exit, ExitCode::SUCCESS);
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    let markdown = completed.lines.join("\n");
    assert!(
        markdown.contains("# Approve; no remote configured\n"),
        "{markdown}"
    );
    assert!(markdown.contains("0 Line comments"), "{markdown}");
    assert!(!markdown.contains("Revise Head"), "{markdown}");
    Ok(())
}
