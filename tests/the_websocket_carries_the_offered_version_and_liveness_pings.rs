#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/socket.rs"]
mod socket;

use futures_util::StreamExt;
use prost::Message;
use review::DiffVersionOffer;
use std::error::Error;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;

type TestResult = Result<(), Box<dyn Error>>;

const LIVENESS_PINGS: usize = 2;
const PING_DEADLINE: Duration = Duration::from_secs(15);
const SESSION_VERSION: i32 = 1;

fn ping_count(frames: &[Frame]) -> usize {
    frames
        .iter()
        .filter(|frame| matches!(frame, Frame::Ping(_)))
        .count()
}

#[test]
fn the_websocket_carries_the_offered_version_and_liveness_pings_and_nothing_else() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let frames = runtime.block_on(async {
        let request = socket::handshake_request(&socket::socket_url(&review.origin), None)?;
        let (mut socket, _handshake) = tokio_tungstenite::connect_async_with_config(
            request,
            Some(socket::client_limits()),
            false,
        )
        .await?;
        let mut frames: Vec<Frame> = Vec::new();
        let deadline = tokio::time::Instant::now() + PING_DEADLINE;
        while ping_count(&frames) < LIVENESS_PINGS {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            match tokio::time::timeout(remaining, socket.next()).await {
                Ok(Some(Ok(frame))) => frames.push(frame),
                Ok(Some(Err(error))) => return Err(error.into()),
                Ok(None) => {
                    return Err("the WebSocket closed before the second liveness ping".into());
                }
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
        ping_count(&frames) >= LIVENESS_PINGS,
        "expected {LIVENESS_PINGS} liveness pings within {PING_DEADLINE:?}, saw {} in {frames:?}",
        ping_count(&frames)
    );
    assert!(other.is_empty(), "the WebSocket carried {other:?}");

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}
