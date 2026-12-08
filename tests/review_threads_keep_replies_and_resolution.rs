#[path = "common/feedback.rs"]
mod feedback;
#[path = "common/repository.rs"]
mod repository;

use prost::Message;
use reqwest::blocking::{Client, Response};
use review::{
    Anchor, GenericComment, Judgment, JudgmentKind, LineComment, ReviewComments, ReviewThread,
    ReviewThreadResolution, Side, WriteLineComment, WriteReviewReply,
};
use std::error::Error;

fn post(
    client: &Client,
    origin: &str,
    path: &str,
    body: &impl Message,
) -> Result<Response, reqwest::Error> {
    client
        .post(format!("{origin}/api/{path}"))
        .header("content-type", "application/x-protobuf")
        .body(body.encode_to_vec())
        .send()
}

fn exercise_thread(client: &Client, origin: &str, id: i32) -> Result<(), Box<dyn Error>> {
    let reply_path = format!("review-thread/{id}/reply");
    let resolution_path = format!("review-thread/{id}/resolution");
    let empty = post(
        client,
        origin,
        &reply_path,
        &WriteReviewReply {
            body: "  ".to_owned(),
        },
    )?;
    assert_eq!(empty.status().as_u16(), 400);
    let response = post(
        client,
        origin,
        &reply_path,
        &WriteReviewReply {
            body: "  The plan is preserved.  ".to_owned(),
        },
    )?;
    assert_eq!(response.status().as_u16(), 200);
    let replied = ReviewThread::decode(response.bytes()?)?;
    assert_eq!(
        replied.replies.first().map(|reply| reply.body.as_str()),
        Some("The plan is preserved.")
    );
    assert_eq!(
        replied.replies.first().map(|reply| reply.author.as_str()),
        Some("User")
    );
    for resolved in [true, false, true] {
        let response = post(
            client,
            origin,
            &resolution_path,
            &ReviewThreadResolution { resolved },
        )?;
        assert_eq!(response.status().as_u16(), 200);
        let updated = ReviewThread::decode(response.bytes()?)?;
        assert_eq!(updated.resolved, resolved);
        assert_eq!(updated.replies, replied.replies);
    }
    let blocked = post(
        client,
        origin,
        &reply_path,
        &WriteReviewReply {
            body: "Reopen first.".to_owned(),
        },
    )?;
    assert_eq!(blocked.status().as_u16(), 409);
    Ok(())
}

#[test]
fn review_threads_keep_replies_and_resolution() -> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let running = feedback::start(temporary.path())?;
    let client = Client::new();
    let anchor = Anchor {
        path: repository::PLAN_PATH.to_owned(),
        side: Side::Head.into(),
        start_line: 17,
        end_line: 17,
    };
    let response = post(
        &client,
        &running.origin,
        "review-comment",
        &WriteLineComment {
            diff_version: 1,
            anchor: Some(anchor.clone()),
            body: "Preserve the plan.".to_owned(),
        },
    )?;
    assert_eq!(response.status().as_u16(), 200);
    let original = LineComment::decode(response.bytes()?)?;
    let thread = original.thread.as_ref().ok_or("missing Review thread")?;
    assert!(thread.id > 0);
    assert_eq!(thread.author, "User");
    exercise_thread(&client, &running.origin, thread.id)?;
    let restored = client
        .get(format!("{}/api/review-comment/1", running.origin))
        .send()?;
    let restored = ReviewComments::decode(restored.bytes()?)?;
    let captured = restored
        .line_comments
        .first()
        .ok_or("missing Line comment")?;
    assert_eq!(captured.anchor.as_ref(), Some(&anchor));
    assert_eq!(captured.quoted_text, original.quoted_text);
    assert_eq!(
        captured.thread.as_ref().map(|thread| thread.resolved),
        Some(true)
    );
    let generic = post(
        &client,
        &running.origin,
        "generic-comment",
        &GenericComment {
            body: "A Generic discussion.".to_owned(),
            thread: None,
        },
    )?;
    let generic = GenericComment::decode(generic.bytes()?)?;
    exercise_thread(
        &client,
        &running.origin,
        generic.thread.as_ref().ok_or("missing Generic thread")?.id,
    )?;
    let response = post(
        &client,
        &running.origin,
        "judgment",
        &Judgment {
            kind: JudgmentKind::FixReviewComments.into(),
            diff_version: Some(1),
        },
    )?;
    assert_eq!(response.status().as_u16(), 400);
    let response = post(
        &client,
        &running.origin,
        "generic-comment",
        &GenericComment {
            body: "Unresolved work.".to_owned(),
            thread: None,
        },
    )?;
    assert_eq!(response.status().as_u16(), 200);
    let response = post(
        &client,
        &running.origin,
        "judgment",
        &Judgment {
            kind: JudgmentKind::FixReviewComments.into(),
            diff_version: Some(1),
        },
    )?;
    assert_eq!(response.status().as_u16(), 200);
    let completed = running.finish()?;
    assert_eq!(completed.exit, std::process::ExitCode::from(10));
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    let markdown = completed.lines.last().ok_or("no Review output")?;
    let (active, resolved) = markdown
        .split_once("## Resolved threads")
        .ok_or("missing resolved history")?;
    assert!(active.contains("Unresolved work."), "{markdown}");
    assert!(!active.contains("Preserve the plan."), "{markdown}");
    assert!(resolved.contains("Preserve the plan."), "{markdown}");
    assert!(resolved.contains("The plan is preserved."), "{markdown}");
    Ok(())
}
