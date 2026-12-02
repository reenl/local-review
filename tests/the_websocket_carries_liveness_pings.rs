mod common;

use futures_util::StreamExt;
use review::MAX_PUSHED_MESSAGE_BYTES;
use std::error::Error;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

type TestResult = Result<(), Box<dyn Error>>;

const LIVENESS_PING_INTERVAL: Duration = Duration::from_secs(5);
const WATCH_WINDOW: Duration = Duration::from_secs(6);

fn client_limits() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_PUSHED_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_PUSHED_MESSAGE_BYTES))
}

#[test]
fn the_websocket_carries_liveness_pings_and_nothing_else() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;
    let url = common::socket_url(&review.origin);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let frames = runtime.block_on(async {
        let (mut socket, _handshake) =
            tokio_tungstenite::connect_async_with_config(&url, Some(client_limits()), false)
                .await?;
        let mut frames: Vec<Message> = Vec::new();
        let window = tokio::time::Instant::now() + WATCH_WINDOW;
        while tokio::time::Instant::now() < window {
            let remaining = window.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, socket.next()).await {
                Ok(Some(Ok(message))) => frames.push(message),
                Ok(Some(Err(error))) => return Err(error.into()),
                Ok(None) => return Err("the WebSocket closed mid-window".into()),
                Err(_elapsed) => break,
            }
        }
        Ok::<Vec<Message>, Box<dyn Error>>(frames)
    })?;

    assert!(
        matches!(frames.first(), Some(Message::Ping(_))),
        "the Review session pushed {frames:?} before it had pinged"
    );
    let pushed: Vec<&Message> = frames
        .iter()
        .filter(|message| !matches!(message, Message::Ping(_)))
        .collect();
    assert!(pushed.is_empty(), "the WebSocket carried {pushed:?}");
    assert!(
        frames.len() > 1,
        "expected a second liveness ping within {:?}, saw {:?}",
        LIVENESS_PING_INTERVAL,
        frames.len()
    );

    review.interrupt()?;
    let status = review.wait()?;
    assert!(status.success(), "exit {:?}", status.code());
    Ok(())
}
