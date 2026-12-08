use crate::protocol::{GenericComment, Judgment, OpenReviewClient, WriteLineComment};
use crate::review_session::FeedbackError;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::{get, post};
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
        axum::serve(listener, router(Arc::clone(&session)))
            .with_graceful_shutdown(wait_for_ending(interrupt, session))
            .await
    })
}

fn router(session: Arc<ReviewSession>) -> Router {
    Router::new()
        .route("/api/diff-version/{selector}", get(fetch_diff_version))
        .route("/api/ws", get(accept_websocket))
        .route("/api/review-session/client", post(open_review_client))
        .route(
            "/api/review-comment",
            get(fetch_review_comments).post(write_line_comment),
        )
        .route("/api/generic-comment", post(write_generic_comment))
        .route(
            "/api/review-comment/{selector}",
            get(fetch_displayed_review_comments),
        )
        .route("/api/review-thread/{id}/reply", post(write_review_reply))
        .route(
            "/api/review-thread/{id}/resolution",
            post(resolve_review_thread),
        )
        .route("/api/judgment", post(take_judgment))
        .fallback(assets::respond)
        .with_state(session)
}

async fn wait_for_ending(mut interrupt: tokio::signal::unix::Signal, session: Arc<ReviewSession>) {
    tokio::select! {
        () = session.poll() => {},
        _ = interrupt.recv() => session.interrupt(),
        () = session.ended() => {},
        () = session.disconnected() => session.interrupt(),
    }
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
    Query(parameters): Query<std::collections::BTreeMap<String, String>>,
    headers: HeaderMap,
    State(session): State<Arc<ReviewSession>>,
) -> Response {
    if !ws::handshake_is_ours(headers.get("origin"), session.address()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let id = if let Some(id) = parameters.get("client") {
        if session.client_version(id).is_none() {
            return StatusCode::NOT_FOUND.into_response();
        }
        id.clone()
    } else {
        match session.open_client(None) {
            Ok(client) => client.id,
            Err(error) => return feedback_error(&error),
        }
    };
    upgrade
        .max_message_size(ws::MAX_PUSHED_MESSAGE_BYTES)
        .max_frame_size(ws::MAX_PUSHED_MESSAGE_BYTES)
        .on_upgrade(move |socket| async move {
            session.client_connected(&id);
            let missed_pings = tokio::select! {
                missed = ws::carry(socket, session.offers()) => missed,
                () = session.ended() => false,
            };
            session.client_disconnected(&id, missed_pings);
        })
}

async fn open_review_client(
    State(session): State<Arc<ReviewSession>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !action_is_ours(&headers, &session) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(request) = OpenReviewClient::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match session.open_client(request.accepted_version) {
        Ok(client) => protobuf_body(&client.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}

fn protobuf_body(bytes: &[u8]) -> Response {
    let mut response = Body::from(bytes.to_vec()).into_response();
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static(PROTOBUF_CONTENT_TYPE),
    );
    response
}

fn action_is_ours(headers: &HeaderMap, session: &ReviewSession) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        == Some(PROTOBUF_CONTENT_TYPE)
        && ws::handshake_is_ours(headers.get("origin"), session.address())
}

fn feedback_error(error: &FeedbackError) -> Response {
    let status = match error {
        FeedbackError::Ended | FeedbackError::ResolvedThread => StatusCode::CONFLICT,
        FeedbackError::UnknownThread | FeedbackError::InvalidDiffVersion => StatusCode::NOT_FOUND,
        FeedbackError::Unavailable => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::BAD_REQUEST,
    };
    (status, error.to_string()).into_response()
}

async fn fetch_review_comments(State(session): State<Arc<ReviewSession>>) -> Response {
    match session.review_comments() {
        Ok(captured) => protobuf_body(&captured.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}

async fn fetch_displayed_review_comments(
    Path(selector): Path<String>,
    State(session): State<Arc<ReviewSession>>,
) -> Response {
    let Some(VersionSelector::Number(number)) = VersionSelector::parse(&selector) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match session.review_comments_at(number) {
        Ok(captured) => protobuf_body(&captured.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}

async fn write_line_comment(
    State(session): State<Arc<ReviewSession>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !action_is_ours(&headers, &session) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(request) = WriteLineComment::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match session.write_line_comment(request) {
        Ok(captured) => protobuf_body(&captured.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}

async fn take_judgment(
    State(session): State<Arc<ReviewSession>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !action_is_ours(&headers, &session) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(judgment) = Judgment::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match session.judge(judgment) {
        Ok(()) => protobuf_body(&[]),
        Err(error) => feedback_error(&error),
    }
}

async fn write_generic_comment(
    State(session): State<Arc<ReviewSession>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !action_is_ours(&headers, &session) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(request) = GenericComment::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match session.write_generic_comment(&request) {
        Ok(captured) => protobuf_body(&captured.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}

async fn write_review_reply(
    Path(id): Path<i32>,
    State(session): State<Arc<ReviewSession>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !action_is_ours(&headers, &session) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(request) = crate::protocol::WriteReviewReply::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match session.write_review_reply(id, &request) {
        Ok(thread) => protobuf_body(&thread.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}

async fn resolve_review_thread(
    Path(id): Path<i32>,
    State(session): State<Arc<ReviewSession>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !action_is_ours(&headers, &session) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(request) = crate::protocol::ReviewThreadResolution::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match session.resolve_review_thread(id, request) {
        Ok(thread) => protobuf_body(&thread.encode_to_vec()),
        Err(error) => feedback_error(&error),
    }
}
