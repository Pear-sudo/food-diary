pub mod auth;
pub mod db;
pub mod error;
mod export;
mod ingredients;
mod insights;
pub mod invites;
mod meals;
mod pdf;
mod range;
mod stool;
mod symptoms;
mod visitor;
mod web;

use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue, header};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde_json::json;
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;

use db::Db;
use error::ApiError;
use visitor::Failures;

#[derive(Clone)]
pub struct App {
    db: Db,
    /// Lets anyone create an account, without an invitation code.
    open_signup: bool,
    hashing: Arc<Semaphore>,
    failures: Arc<Failures>,
}

impl App {
    pub fn new(db: Db, open_signup: bool) -> Self {
        Self { db, open_signup, hashing: Arc::new(Semaphore::new(2)), failures: Arc::default() }
    }
}

const SECURITY_HEADERS: [(HeaderName, &str); 5] = [
    (
        header::CONTENT_SECURITY_POLICY,
        "default-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; \
         form-action 'self'; frame-ancestors 'none'",
    ),
    (header::REFERRER_POLICY, "same-origin"),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::X_FRAME_OPTIONS, "DENY"),
    // A private diary has no business in a search index.
    (HeaderName::from_static("x-robots-tag"), "noindex, nofollow"),
];

pub fn router(app: App) -> Router {
    let api = Router::new()
        .route("/health", get(async || Json(json!({ "status": "ok" }))))
        .route("/config", get(auth::config))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/ingredients", get(ingredients::autocomplete).post(ingredients::create))
        .route("/ingredients/all", get(ingredients::list))
        .route("/ingredients/{id}", patch(ingredients::rename).delete(ingredients::delete))
        .route("/meals", get(meals::list).post(meals::create))
        .route("/meals/{id}", get(meals::get).put(meals::update).delete(meals::delete))
        .route("/stool-entries", get(stool::list).post(stool::create))
        .route("/stool-entries/scale", get(stool::scale))
        .route("/stool-entries/{id}", get(stool::get).put(stool::update).delete(stool::delete))
        .route("/symptom-entries", get(symptoms::list).post(symptoms::create))
        .route("/symptom-entries/types", get(symptoms::types))
        .route(
            "/symptom-entries/{id}",
            get(symptoms::get).put(symptoms::update).delete(symptoms::delete),
        )
        .route("/timeline", get(insights::timeline))
        .route("/insights", get(insights::insights))
        .route("/export/diary.csv", get(export::csv))
        .route("/export/diary.pdf", get(export::pdf))
        .fallback(async || ApiError::not_found("There is nothing at this address."))
        .layer(DefaultBodyLimit::max(256 * 1024))
        // Diary data must never be written to a browser's or proxy's cache.
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(app);

    let site = Router::new().fallback(web::asset).layer(CompressionLayer::new());

    let mut router = Router::new().nest("/api", api).merge(site);
    for (name, value) in SECURITY_HEADERS {
        let value = HeaderValue::from_static(value);
        router = router.layer(SetResponseHeaderLayer::overriding(name, value));
    }
    router
}
