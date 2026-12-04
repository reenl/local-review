use axum::extract::ws::Message;
use axum::extract::ws::WebSocket;
use axum::http::HeaderValue;
use futures_util::SinkExt;
use futures_util::StreamExt;
use prost::Message as _;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::time::interval;

use crate::protocol::DiffVersionOffer;

pub const MAX_PUSHED_MESSAGE_BYTES: usize = 64 * 1024;
const LIVENESS_PING_INTERVAL: Duration = Duration::from_secs(5);

pub fn handshake_is_ours(origin: Option<&HeaderValue>, address: SocketAddr) -> bool {
    let accepted = review_origins(address);
    match origin {
        None => true,
        Some(value) => match value.to_str() {
            Ok(text) => accepted.iter().any(|candidate| candidate == text),
            Err(_not_readable_as_text) => false,
        },
    }
}

fn review_origins(address: SocketAddr) -> [String; 2] {
    [
        format!("http://{address}"),
        format!("http://localhost:{}", address.port()),
    ]
}

pub async fn carry(socket: WebSocket, offer: DiffVersionOffer) {
    let (mut sink, mut stream) = socket.split();
    let mut pinger = interval(LIVENESS_PING_INTERVAL);
    if sink
        .send(Message::Binary(offer.encode_to_vec().into()))
        .await
        .is_err()
    {
        return;
    }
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
