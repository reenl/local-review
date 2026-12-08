#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/feedback.rs"]
mod feedback;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;
#[path = "common/socket.rs"]
mod socket;

use futures_util::StreamExt;
use prost::Message;
use review::DiffVersionOffer;
use std::error::Error;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;

fn open_client(origin: &str) -> Result<review::ReviewClient, Box<dyn Error>> {
    let response = reqwest::blocking::Client::new()
        .post(format!("{origin}/api/review-session/client"))
        .header("content-type", "application/x-protobuf")
        .body(
            review::OpenReviewClient {
                accepted_version: Some(1),
            }
            .encode_to_vec(),
        )
        .send()?
        .error_for_status()?;
    Ok(review::ReviewClient::decode(response.bytes()?)?)
}

fn accept(
    origin: &str,
    id: &str,
    number: i32,
) -> Result<reqwest::blocking::Response, reqwest::Error> {
    reqwest::blocking::Client::new()
        .post(format!(
            "{origin}/api/review-session/client/{id}/diff-version"
        ))
        .header("content-type", "application/x-protobuf")
        .body(review::AcceptDiffVersion { number }.encode_to_vec())
        .send()
}

#[test]
fn a_newer_diff_version_is_offered_never_drawn() -> Result<(), Box<dyn Error>> {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let review = feedback::start(temporary.path())?;
    let displayed = diff_version::fetch_diff_version(&review.origin, "1")?;
    let first = open_client(&review.origin)?;
    let second = open_client(&review.origin)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let request = socket::handshake_request(&socket::socket_url(&review.origin), None)?;
        let (mut client, _) = tokio_tungstenite::connect_async_with_config(
            request,
            Some(socket::client_limits()),
            false,
        )
        .await?;
        repository::write_file(temporary.path(), repository::PLAN_PATH, "a newer plan\n")?;
        let head = repository::commit(&repository, repository::FEATURE, "a newer plan")?;
        let offer = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(frame) = client.next().await {
                if let Frame::Binary(payload) = frame? {
                    let offer = DiffVersionOffer::decode(payload)?;
                    if offer.number > 1 {
                        return Ok::<_, Box<dyn Error>>(offer);
                    }
                }
            }
            Err("the socket closed before offering a newer Diff version".into())
        })
        .await??;
        assert_eq!(offer.number, 2);
        Ok::<_, Box<dyn Error>>(head)
    })?;
    assert_eq!(
        diff_version::fetch_diff_version(&review.origin, "1")?,
        displayed
    );
    let accepted = diff_version::fetch_diff_version(&review.origin, "2")?;
    assert_eq!(accepted.number, 2);
    assert_ne!(accepted.head_oid, displayed.head_oid);
    assert_eq!(accepted.base_ref, displayed.base_ref);
    assert_eq!(accepted.head_ref, displayed.head_ref);
    let response = accept(&review.origin, &first.id, 2)?;
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(
        review::ReviewClient::decode(response.bytes()?)?,
        review::ReviewClient {
            id: first.id.clone(),
            accepted_version: 2
        }
    );
    assert_eq!(accept(&review.origin, &first.id, 1)?.status().as_u16(), 400);
    let response = accept(&review.origin, &second.id, 1)?;
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(review::ReviewClient::decode(response.bytes()?)?, second);
    let response = reqwest::blocking::Client::new()
        .post(format!("{}/api/judgment", review.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            review::Judgment {
                kind: review::JudgmentKind::Approve.into(),
                diff_version: Some(2),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let completed = review.finish()?;
    assert_eq!(completed.exit, std::process::ExitCode::SUCCESS);
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    let markdown = completed.lines.last().ok_or("no review output")?;
    assert!(markdown.contains("Diff version: 2"), "{markdown}");
    assert!(markdown.contains(&accepted.head_oid), "{markdown}");
    Ok(())
}
