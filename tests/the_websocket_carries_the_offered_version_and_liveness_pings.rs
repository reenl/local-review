#[path = "common/review.rs"]
mod harness;
#[path = "common/socket.rs"]
mod socket;

use futures_util::StreamExt;
use prost::Message;
use review::DiffVersionOffer;
use std::error::Error;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;

type TestResult = Result<(), Box<dyn Error>>;

const PUSH_WINDOW: Duration = Duration::from_secs(6);
const LIVENESS_PINGS: usize = 2;
const SESSION_VERSION: i32 = 1;

#[test]
fn the_websocket_carries_the_offered_version_and_liveness_pings_and_nothing_else() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let (mut review, _startup) = harness::start(&["--no-open"], temporary.path(), None)?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let frames = runtime.block_on(async {
        let (mut socket, _handshake) = tokio_tungstenite::connect_async_with_config(
            &socket::socket_url(&review.origin),
            Some(socket::client_limits()),
            false,
        )
        .await?;
        let mut frames: Vec<Frame> = Vec::new();
        let deadline = tokio::time::Instant::now() + PUSH_WINDOW;
        while tokio::time::Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, socket.next()).await {
                Ok(Some(Ok(frame))) => frames.push(frame),
                Ok(Some(Err(error))) => return Err(error.into()),
                Ok(None) => return Err("the WebSocket closed mid-window".into()),
                Err(_elapsed) => break,
            }
        }
        Ok::<Vec<Frame>, Box<dyn Error>>(frames)
    })?;

    let offers: Vec<DiffVersionOffer> = frames
        .iter()
        .filter_map(|frame| match frame {
            Frame::Binary(payload) => DiffVersionOffer::decode(payload.clone()).ok(),
            _ => None,
        })
        .collect();
    let pings = frames
        .iter()
        .filter(|frame| matches!(frame, Frame::Ping(_)))
        .count();
    let other: Vec<&Frame> = frames
        .iter()
        .filter(|frame| !matches!(frame, Frame::Ping(_) | Frame::Binary(_)))
        .collect();

    assert_eq!(offers.len(), 1, "the WebSocket carried {offers:?}");
    assert_eq!(
        offers.first().map(|offer| offer.number),
        Some(SESSION_VERSION)
    );
    assert!(
        pings >= LIVENESS_PINGS,
        "expected at least {LIVENESS_PINGS} liveness pings, saw {pings} in {frames:?}"
    );
    assert!(other.is_empty(), "the WebSocket carried {other:?}");

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}
