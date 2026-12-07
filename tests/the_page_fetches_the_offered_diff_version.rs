#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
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

type TestResult = Result<(), Box<dyn Error>>;

const OFFER_WINDOW: Duration = Duration::from_secs(10);

fn offered_number(socket_url: &str, page_origin: &str) -> Result<i32, Box<dyn Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let request = socket::handshake_request(socket_url, Some(page_origin))?;
        let (mut socket, _handshake) = tokio_tungstenite::connect_async_with_config(
            request,
            Some(socket::client_limits()),
            false,
        )
        .await?;
        let deadline = tokio::time::Instant::now() + OFFER_WINDOW;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, socket.next()).await {
                Ok(Some(Ok(Frame::Binary(payload)))) => {
                    return Ok(DiffVersionOffer::decode(payload.clone())?.number);
                }
                Ok(Some(Ok(_control))) => {}
                Ok(Some(Err(error))) => return Err(error.into()),
                Ok(None) => return Err("the Review session closed the socket".into()),
                Err(_elapsed) => return Err("the Review session pushed no offer".into()),
            }
        }
    })
}

fn file_paths(version: &review::DiffVersion) -> Vec<String> {
    version.files.iter().map(|file| file.path.clone()).collect()
}

#[test]
fn the_page_fetches_the_diff_version_the_socket_offers() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;

    let shown = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let offer = offered_number(&socket::socket_url(&review.origin), &review.origin)?;
    let offered = diff_version::fetch_diff_version(&review.origin, &offer.to_string())?;

    assert_eq!(offer, shown.number, "the socket offered {offer}");
    assert_eq!(offered.number, offer);
    assert_eq!(file_paths(&offered), file_paths(&shown));

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}
