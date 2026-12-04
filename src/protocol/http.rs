use axum::Router;
use axum::body::Body;
use axum::extract::Path;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::get;
use prost::Message;
use std::net::SocketAddr;
use std::net::TcpListener;
use std::sync::Arc;

use crate::protocol::assets;
use crate::protocol::ws;
use crate::review_session::ReviewSession;
use crate::review_session::VersionSelector;

pub(crate) const PROTOBUF_CONTENT_TYPE: &str = "application/x-protobuf";
const LOCALHOST: &str = "127.0.0.1:0";

pub fn bind() -> std::io::Result<(TcpListener, SocketAddr)> {
    let listener = TcpListener::bind(LOCALHOST)?;
    let address = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    Ok((listener, address))
}

pub fn serve(
    listener: TcpListener,
    session: Arc<ReviewSession>,
    announce: impl FnOnce(&ReviewSession),
) -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
        announce(&session);
        let listener = tokio::net::TcpListener::from_std(listener)?;
        axum::serve(listener, router(session))
            .with_graceful_shutdown(wait_for_interrupt(interrupt))
            .await
    })
}

fn router(session: Arc<ReviewSession>) -> Router {
    Router::new()
        .route("/api/diff-version/{selector}", get(fetch_diff_version))
        .route("/api/ws", get(accept_websocket))
        .fallback(assets::respond)
        .with_state(session)
}

async fn wait_for_interrupt(mut interrupt: tokio::signal::unix::Signal) {
    let _ = interrupt.recv().await;
}

async fn fetch_diff_version(
    Path(selector): Path<String>,
    State(session): State<Arc<ReviewSession>>,
) -> Response {
    let requested = VersionSelector::parse(&selector);
    match requested.and_then(|selector| session.diff_version(selector)) {
        Some(version) => protobuf_body(&version.encode_to_vec()),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn accept_websocket(
    upgrade: WebSocketUpgrade,
    headers: HeaderMap,
    State(session): State<Arc<ReviewSession>>,
) -> Response {
    if !ws::handshake_is_ours(headers.get("origin"), session.address()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade
        .max_message_size(ws::MAX_PUSHED_MESSAGE_BYTES)
        .max_frame_size(ws::MAX_PUSHED_MESSAGE_BYTES)
        .on_upgrade(move |socket| ws::carry(socket, session.offer_of_latest()))
}

fn protobuf_body(bytes: &[u8]) -> Response {
    let mut response = Body::from(bytes.to_vec()).into_response();
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static(PROTOBUF_CONTENT_TYPE),
    );
    response
}
