#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/socket.rs"]
mod socket;

use std::error::Error;
use tokio_tungstenite::tungstenite::error::Error as WebSocketError;

type TestResult = Result<(), Box<dyn Error>>;

const STRANGER_ORIGINS: [&str; 3] = [
    "http://127.0.0.1:9",
    "http://localhost:9",
    "http://example.com",
];

fn handshake_status(url: &str, origin: Option<&str>) -> Result<u16, Box<dyn Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let request = socket::handshake_request(url, origin)?;
        match tokio_tungstenite::connect_async_with_config(
            request,
            Some(socket::client_limits()),
            false,
        )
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
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let status = handshake_status(&socket::socket_url(&review.origin), Some(&review.origin))?;
    assert_eq!(status, 101);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}

#[test]
fn the_websocket_accepts_the_same_page_spelled_as_localhost() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let localhost = review.origin.replace("127.0.0.1", "localhost");
    let status = handshake_status(&socket::socket_url(&review.origin), Some(&localhost))?;
    assert_eq!(status, 101);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}

#[test]
fn the_websocket_accepts_a_handshake_that_carries_no_origin() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let status = handshake_status(&socket::socket_url(&review.origin), None)?;
    assert_eq!(status, 101);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}

#[test]
fn the_websocket_refuses_a_page_that_is_not_the_reviews_own() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    for stranger in STRANGER_ORIGINS {
        let status = handshake_status(&socket::socket_url(&review.origin), Some(stranger))?;
        assert_eq!(status, 403, "{stranger} was accepted");
    }
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
