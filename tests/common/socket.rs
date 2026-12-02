use review::MAX_PUSHED_MESSAGE_BYTES;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

const REVIEW_SOCKET_ROUTE: &str = "/api/ws";

pub fn socket_url(origin: &str) -> String {
    origin.replace("http://", "ws://") + REVIEW_SOCKET_ROUTE
}

pub fn client_limits() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_PUSHED_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_PUSHED_MESSAGE_BYTES))
}
