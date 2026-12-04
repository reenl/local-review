use axum::body::Body;
use axum::extract::OriginalUri;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use axum::response::Response;
use rust_embed::RustEmbed;

const INDEX: &str = "index.html";
const UNKNOWN_CONTENT_TYPE: &str = "application/octet-stream";

#[derive(RustEmbed)]
#[folder = "frontend/dist/"]
pub struct ClientAssets;

pub async fn respond(OriginalUri(uri): OriginalUri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let key = if path.is_empty() { INDEX } else { path };
    let Some(asset) = ClientAssets::get(key) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let content_type = HeaderValue::from_str(asset.metadata.mimetype())
        .unwrap_or_else(|_| HeaderValue::from_static(UNKNOWN_CONTENT_TYPE));
    let mut response = Body::from(asset.data.to_vec()).into_response();
    response.headers_mut().insert(CONTENT_TYPE, content_type);
    response
}
