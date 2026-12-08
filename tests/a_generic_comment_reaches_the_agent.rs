#[path = "common/feedback.rs"]
mod feedback;
#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::Client;
use review::GenericComment;
use review::Judgment;
use review::JudgmentKind;
use review::ReviewComments;
use std::error::Error;
use std::process::ExitCode;

#[test]
fn a_generic_comment_needs_no_anchor_and_reaches_the_agent() -> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    let base = repository::tip(&repo, "main")?.to_string();
    let head = repository::tip(&repo, "feature")?.to_string();
    let running = feedback::start(temporary.path())?;
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let url = format!("{}/api/generic-comment", running.origin);
    let empty = client
        .post(&url)
        .header("content-type", "application/x-protobuf")
        .body(
            GenericComment {
                thread: None,
                body: " \n ".to_owned(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(empty.status().as_u16(), 400);
    let response = client
        .post(&url)
        .header("content-type", "application/x-protobuf")
        .body(
            GenericComment {
                thread: None,
                body: " Explain the overall approach. ".to_owned(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let captured = GenericComment::decode(response.bytes()?)?;
    assert_eq!(captured.body, "Explain the overall approach.");
    let restored = client
        .get(format!("{}/api/review-comment", running.origin))
        .send()?;
    assert_eq!(
        ReviewComments::decode(restored.bytes()?)?.generic_comments,
        vec![captured]
    );
    repository::write_file(
        temporary.path(),
        repository::PLAN_PATH,
        "changed after the Review opened\n",
    )?;
    repository::commit(
        &repo,
        "feature",
        "a later commit outside the displayed Diff version",
    )?;
    let judgment = client
        .post(format!("{}/api/judgment", running.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            Judgment {
                diff_version: None,
                kind: JudgmentKind::FixReviewComments.into(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(judgment.status().as_u16(), 200);
    let completed = running.finish()?;
    assert_eq!(completed.exit, ExitCode::from(10));
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    assert!(completed.lines.contains(&format!(
        "Diff version 1: Base main ({base}); Head feature ({head}); merge base {base}"
    )));
    let markdown = completed.lines.join("\n");
    assert!(markdown.contains(&format!(
        "Base: main ({base})\nHead: feature ({head})\nMerge base: {base}\nDiff version: 1"
    )));
    assert!(
        markdown.contains("0 Line comments, 1 Generic comment"),
        "{markdown}"
    );
    assert!(
        markdown.contains("## Generic comments\n\n**User**\n\nExplain the overall approach."),
        "{markdown}"
    );
    Ok(())
}
