use axum::extract::ws::Message;
use axum::extract::ws::WebSocket;
use axum::http::HeaderValue;
use futures_util::SinkExt;
use futures_util::StreamExt;
use prost::Message as _;
use std::net::SocketAddr;
use tokio::time::interval;

use crate::protocol::DiffVersionOffer;
use crate::review_session::{LIVENESS_PING_INTERVAL, MISSED_PING_LIMIT};

pub const MAX_PUSHED_MESSAGE_BYTES: usize = 64 * 1024;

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

pub async fn carry(socket: WebSocket, mut offers: tokio::sync::watch::Receiver<i32>) -> bool {
    let (mut sink, mut stream) = socket.split();
    let mut pinger = interval(LIVENESS_PING_INTERVAL);
    let offer = DiffVersionOffer {
        number: *offers.borrow_and_update(),
    };
    if sink
        .send(Message::Binary(offer.encode_to_vec().into()))
        .await
        .is_err()
    {
        return false;
    }
    let mut awaiting_pong = false;
    let mut missed_pings = 0;
    let mut sequence = 0_u64;
    loop {
        tokio::select! {
            _ = pinger.tick() => {
                if awaiting_pong {
                    missed_pings += 1;
                    if missed_pings >= MISSED_PING_LIMIT {
                        return true;
                    }
                }
                sequence += 1;
                awaiting_pong = true;
                if sink.send(Message::Ping(sequence.to_be_bytes().to_vec().into())).await.is_err() {
                    break;
                }
            }
            changed = offers.changed() => {
                if changed.is_err() {
                    break;
                }
                let offer = DiffVersionOffer { number: *offers.borrow_and_update() };
                if sink.send(Message::Binary(offer.encode_to_vec().into())).await.is_err() {
                    break;
                }
            }
            received = stream.next() => {
                match received {
                    Some(Ok(Message::Pong(payload))) if payload.as_ref() == sequence.to_be_bytes() => {
                        awaiting_pong = false;
                        missed_pings = 0;
                    }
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
    false
}
