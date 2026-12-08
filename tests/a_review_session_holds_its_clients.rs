#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;

use futures_util::{SinkExt, StreamExt};
use prost::Message;
use reqwest::blocking::Client;
use review::{
    DiffVersion, DiffVersionOffer, GenericComment, OpenReviewClient, ReviewClient, ReviewComments,
};
use std::error::Error;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;

type TestResult = Result<(), Box<dyn Error>>;

fn paths(directory: &std::path::Path) -> Result<Vec<std::path::PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        found.push(entry.path());
        if entry.file_type()?.is_dir() {
            found.extend(paths(&entry.path())?);
        }
    }
    found.sort();
    Ok(found)
}

fn open_client(
    origin: &str,
    accepted_version: Option<i32>,
) -> Result<ReviewClient, Box<dyn Error>> {
    let response = Client::new()
        .post(format!("{origin}/api/review-session/client"))
        .header("content-type", "application/x-protobuf")
        .body(OpenReviewClient { accepted_version }.encode_to_vec())
        .send()?
        .error_for_status()?;
    Ok(ReviewClient::decode(response.bytes()?)?)
}

fn socket_url(origin: &str, client: &ReviewClient) -> String {
    format!(
        "{}/api/ws?client={}",
        origin.replace("http://", "ws://"),
        client.id
    )
}

#[test]
fn reconnecting_returns_to_the_same_diff_version_and_saved_review_comments() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = open_client(&review.origin, None)?;
    let http = Client::new();
    let before = http
        .get(format!(
            "{}/api/diff-version/{}",
            review.origin, client.accepted_version
        ))
        .send()?
        .bytes()?;
    http.post(format!("{}/api/generic-comment", review.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            GenericComment {
                body: "Retain this Review comment.".to_owned(),
            }
            .encode_to_vec(),
        )
        .send()?
        .error_for_status()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let url = socket_url(&review.origin, &client);
        let (mut first, _) = tokio_tungstenite::connect_async(&url).await?;
        assert!(matches!(first.next().await, Some(Ok(Frame::Binary(_)))));
        first.close(None).await?;
        drop(first);
        tokio::time::sleep(Duration::from_secs(1)).await;
        let (mut restored, _) = tokio_tungstenite::connect_async(&url).await?;
        let Some(Ok(Frame::Binary(payload))) = restored.next().await else {
            return Err("the reconnected client received no offer".into());
        };
        assert_eq!(
            DiffVersionOffer::decode(payload)?.number,
            client.accepted_version
        );
        restored.close(None).await?;
        Ok::<(), Box<dyn Error>>(())
    })?;
    let after = http
        .get(format!(
            "{}/api/diff-version/{}",
            review.origin, client.accepted_version
        ))
        .send()?
        .bytes()?;
    assert_eq!(DiffVersion::decode(before)?, DiffVersion::decode(after)?);
    let comments = ReviewComments::decode(
        http.get(format!("{}/api/review-comment", review.origin))
            .send()?
            .bytes()?,
    )?;
    assert_eq!(
        comments
            .generic_comments
            .first()
            .map(|comment| comment.body.as_str()),
        Some("Retain this Review comment.")
    );
    let reloaded = open_client(&review.origin, Some(client.accepted_version))?;
    assert_ne!(client.id, reloaded.id);
    assert_eq!(client.accepted_version, reloaded.accepted_version);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}

#[test]
fn a_second_tab_keeps_the_review_session_live_after_the_first_disconnects() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let first = open_client(&review.origin, None)?;
    let second = open_client(&review.origin, None)?;
    assert_ne!(first.id, second.id);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let (mut one, _) =
            tokio_tungstenite::connect_async(socket_url(&review.origin, &first)).await?;
        let (mut two, _) =
            tokio_tungstenite::connect_async(socket_url(&review.origin, &second)).await?;
        let (silent, _) =
            tokio_tungstenite::connect_async(review.origin.replace("http://", "ws://") + "/api/ws")
                .await?;
        assert!(matches!(one.next().await, Some(Ok(Frame::Binary(_)))));
        assert!(matches!(two.next().await, Some(Ok(Frame::Binary(_)))));
        one.close(None).await?;
        drop(one);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(17);
        while tokio::time::Instant::now() < deadline {
            let frame = tokio::time::timeout(Duration::from_secs(6), two.next()).await?;
            assert!(matches!(frame, Some(Ok(Frame::Ping(_)))));
            two.flush().await?;
        }
        two.close(None).await?;
        drop(silent);
        Ok::<(), Box<dyn Error>>(())
    })?;
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}

#[test]
fn three_missed_pongs_end_a_review_even_when_the_socket_stays_open() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let before = paths(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let (silent, _) =
            tokio_tungstenite::connect_async(review.origin.replace("http://", "ws://") + "/api/ws")
                .await?;
        tokio::time::sleep(Duration::from_secs(17)).await;
        let response = reqwest::Client::new()
            .get(format!("{}/api/diff-version/latest", review.origin))
            .send()
            .await;
        assert!(
            response.is_err(),
            "a client that never answers pings kept the session alive"
        );
        drop(silent);
        Ok::<(), Box<dyn Error>>(())
    })?;
    assert_eq!(review.wait()?.code(), Some(12));
    assert_eq!(
        paths(temporary.path())?,
        before,
        "the Review session left files behind"
    );
    Ok(())
}

#[test]
fn a_client_cannot_restore_an_unknown_diff_version_or_open_from_a_stranger_page() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    for (version, origin, content_type, expected) in [
        (Some(99), None, "application/x-protobuf", 400),
        (
            None,
            Some("https://stranger.example"),
            "application/x-protobuf",
            403,
        ),
        (None, None, "application/x-www-form-urlencoded", 403),
    ] {
        let mut request = Client::new()
            .post(format!("{}/api/review-session/client", review.origin))
            .header("content-type", content_type)
            .body(
                OpenReviewClient {
                    accepted_version: version,
                }
                .encode_to_vec(),
            );
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        assert_eq!(request.send()?.status().as_u16(), expected);
    }
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
