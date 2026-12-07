#[path = "common/feedback.rs"]
mod feedback;
#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::Client;
use review::Anchor;
use review::Side;
use review::WriteLineComment;
use std::error::Error;
use std::process::ExitCode;

#[test]
fn an_interrupted_review_preserves_feedback_without_asking_the_agent_to_act()
-> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let running = feedback::start(temporary.path())?;
    let request = WriteLineComment {
        diff_version: 1,
        anchor: Some(Anchor {
            path: repository::PLAN_PATH.to_owned(),
            side: Side::Head.into(),
            start_line: 17,
            end_line: 17,
        }),
        body: "This feedback must survive an interruption.".to_owned(),
    };
    let response = Client::new()
        .post(format!("{}/api/review-comment", running.origin))
        .header("content-type", "application/x-protobuf")
        .body(request.encode_to_vec())
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    if unsafe { libc::kill(libc::getpid(), libc::SIGINT) } != 0 {
        return Err("could not interrupt the Review session".into());
    }
    let completed = running.finish()?;
    assert_eq!(completed.exit, ExitCode::from(12));
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    let markdown = completed.lines.join("\n");
    assert!(markdown.contains("# Interrupted\n"), "{markdown}");
    assert!(
        markdown.contains("Run `review` again before acting"),
        "{markdown}"
    );
    assert!(
        markdown.contains("This feedback must survive an interruption."),
        "{markdown}"
    );
    assert!(!markdown.contains("Revise Head"), "{markdown}");
    Ok(())
}
