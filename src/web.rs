use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

/// The built frontend, compiled into the binary.
#[derive(RustEmbed)]
#[folder = "frontend/dist"]
#[allow_missing = true]
struct Assets;

/// Serves a file, or the app itself for any other path: those are client-side routes.
pub async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let hashed = path.starts_with("assets/");
    let (name, file) = match Assets::get(path) {
        Some(file) => (path, file),
        None if hashed => return StatusCode::NOT_FOUND.into_response(),
        None => match Assets::get("index.html") {
            Some(file) => ("index.html", file),
            None => {
                let hint = "The frontend was not built. Run `npm run build` in frontend/.";
                return (StatusCode::NOT_FOUND, hint).into_response();
            }
        },
    };
    // Names under assets/ contain a hash of their content, so they never go stale.
    let cache = if hashed { "public, max-age=31536000, immutable" } else { "no-cache" };
    let kind = mime_guess::from_path(name).first_or_octet_stream();
    let headers = [(header::CONTENT_TYPE, kind.as_ref()), (header::CACHE_CONTROL, cache)];
    (headers, file.data).into_response()
}
