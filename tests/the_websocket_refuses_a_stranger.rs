mod common;

use review::MAX_PUSHED_MESSAGE_BYTES;
use std::error::Error;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::error::Error as WebSocketError;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

type TestResult = Result<(), Box<dyn Error>>;

fn client_limits() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_PUSHED_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_PUSHED_MESSAGE_BYTES))
}

fn handshake_status(url: &str, origin: Option<&str>) -> Result<u16, Box<dyn Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let mut request = url.into_client_request()?;
        if let Some(origin) = origin {
            request
                .headers_mut()
                .insert("origin", origin.to_owned().parse()?);
        }
        match tokio_tungstenite::connect_async_with_config(request, Some(client_limits()), false)
            .await
        {
            Ok((_socket, response)) => Ok(response.status().as_u16()),
            Err(WebSocketError::Http(response)) => Ok(response.status().as_u16()),
            Err(error) => Err(format!("the WebSocket handshake failed: {error}").into()),
        }
    })
}

#[test]
fn the_websocket_accepts_the_origin_the_review_served() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;
    let status = handshake_status(&common::socket_url(&review.origin), Some(&review.origin))?;
    assert_eq!(status, 101);
    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn the_websocket_accepts_a_handshake_that_carries_no_origin() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;
    let status = handshake_status(&common::socket_url(&review.origin), None)?;
    assert_eq!(status, 101);
    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn the_websocket_refuses_a_page_that_is_not_the_reviews_own() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;
    let stranger = "http://127.0.0.1:9";
    let status = handshake_status(&common::socket_url(&review.origin), Some(stranger))?;
    assert_eq!(status, 403);
    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}
