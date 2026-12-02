#[path = "common/review.rs"]
mod harness;
#[path = "common/response.rs"]
mod response;
#[path = "common/socket.rs"]
mod socket;

use futures_util::StreamExt;
use prost::Message;
use review::DiffVersion;
use review::DiffVersionOffer;
use std::error::Error;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

type TestResult = Result<(), Box<dyn Error>>;

const OFFER_WINDOW: Duration = Duration::from_secs(10);

fn fetch_diff_version(origin: &str, selector: &str) -> Result<DiffVersion, Box<dyn Error>> {
    let response = reqwest::blocking::Client::new()
        .get(format!("{origin}/api/diff-version/{selector}"))
        .send()?;
    assert_eq!(response.status().as_u16(), 200, "{selector} answered");
    assert_eq!(response::content_type(&response), "application/x-protobuf");
    Ok(DiffVersion::decode(response.bytes()?)?)
}

fn file_paths(version: &DiffVersion) -> Vec<String> {
    version.files.iter().map(|file| file.path.clone()).collect()
}

fn offered_number(socket_url: &str, origin: &str) -> Result<i32, Box<dyn Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let mut request = socket_url.into_client_request()?;
        request
            .headers_mut()
            .insert("origin", origin.to_owned().parse()?);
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

#[test]
fn the_page_fetches_the_diff_version_the_socket_offers() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let (mut review, _startup) = harness::start(&["--no-open"], temporary.path(), None)?;

    let shown = fetch_diff_version(&review.origin, "latest")?;
    let offer = offered_number(&socket::socket_url(&review.origin), &review.origin)?;
    let offered = fetch_diff_version(&review.origin, &offer.to_string())?;

    assert_eq!(offer, shown.number, "the socket offered {offer}");
    assert_eq!(offered.number, offer);
    assert_eq!(file_paths(&offered), file_paths(&shown));

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}
