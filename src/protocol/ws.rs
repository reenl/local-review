use axum::extract::ws::Message;
use axum::extract::ws::WebSocket;
use axum::http::HeaderValue;
use futures_util::SinkExt;
use futures_util::StreamExt;
use std::time::Duration;
use tokio::time::interval;

pub const MAX_PUSHED_MESSAGE_BYTES: usize = 64 * 1024;
const LIVENESS_PING_INTERVAL: Duration = Duration::from_secs(5);

pub fn handshake_is_ours(origin: Option<&HeaderValue>, review_origin: &str) -> bool {
    match origin {
        None => true,
        Some(value) => value.to_str().is_ok_and(|text| text == review_origin),
    }
}

pub async fn carry(socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    let mut pinger = interval(LIVENESS_PING_INTERVAL);
    loop {
        tokio::select! {
            _ = pinger.tick() => {
                if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            received = stream.next() => {
                match received {
                    Some(Ok(Message::Ping(payload))) => {
                        if sink.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
    let _ = sink.close().await;
}
