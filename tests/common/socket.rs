use review::MAX_PUSHED_MESSAGE_BYTES;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

const REVIEW_SOCKET_ROUTE: &str = "/api/ws";
const ORIGIN_HEADER: &str = "origin";

pub fn socket_url(origin: &str) -> String {
    origin.replace("http://", "ws://") + REVIEW_SOCKET_ROUTE
}

pub fn client_limits() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_PUSHED_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_PUSHED_MESSAGE_BYTES))
}

pub fn handshake_request(
    url: &str,
    origin: Option<&str>,
) -> Result<Request, Box<dyn std::error::Error>> {
    let mut request = url.into_client_request()?;
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert(ORIGIN_HEADER, origin.to_owned().parse()?);
    }
    Ok(request)
}
