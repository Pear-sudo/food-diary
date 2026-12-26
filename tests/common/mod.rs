#![allow(dead_code)]

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode, header};
use food_diary::db::Db;
use food_diary::{App, Settings, invites, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

pub const PASSWORD: &str = "password1234";

/// A server with its own empty database, called without going through the network.
pub struct Server {
    pub db: Db,
    pub dir: TempDir,
    router: Router,
    users: AtomicUsize,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub bytes: Bytes,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).expect("a JSON body")
    }

    pub fn text(&self) -> String {
        String::from_utf8(self.bytes.to_vec()).expect("a UTF-8 body")
    }

    #[track_caller]
    pub fn expect(self, status: u16) -> Self {
        let body = String::from_utf8_lossy(&self.bytes);
        assert_eq!(self.status.as_u16(), status, "{body}");
        self
    }

    #[track_caller]
    pub fn expect_field_error(self, field: &str) {
        let body = self.expect(400).json();
        assert!(body["errors"][field].is_string(), "no error for {field}: {body}");
    }

    pub fn id(&self) -> String {
        self.json()["id"].as_str().expect("an id").to_owned()
    }

    pub fn cookie(&self) -> &str {
        self.headers[header::SET_COOKIE].to_str().unwrap()
    }

    pub fn token(&self) -> String {
        let value = self.cookie().strip_prefix("fd_session=").unwrap();
        value.split(';').next().unwrap().to_owned()
    }
}

impl Server {
    pub fn new() -> Self {
        Self::with(Settings::default())
    }

    pub fn with(settings: Settings) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("test.db")).unwrap();
        let router = router(App::new(db.clone(), settings))
            .layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50000))));
        Self { db, dir, router, users: AtomicUsize::new(0) }
    }

    pub async fn send(&self, request: Request<Body>) -> Reply {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        Reply { status: parts.status, headers: parts.headers, bytes }
    }

    pub async fn call(&self, method: &str, path: &str, token: &str, body: Option<Value>) -> Reply {
        let mut request = Request::builder().method(method).uri(path);
        if !token.is_empty() {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match body {
            Some(json) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        self.send(request.body(body).unwrap()).await
    }

    /// Signs in through a proxy that reports this visitor.
    pub async fn login_from(&self, address: &str, username: &str, password: &str) -> Reply {
        let body = json!({ "username": username, "password": password }).to_string();
        let request = Request::post("/api/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-for", address);
        self.send(request.body(Body::from(body)).unwrap()).await
    }

    pub async fn get(&self, path: &str, token: &str) -> Reply {
        self.call("GET", path, token, None).await
    }

    pub async fn post(&self, path: &str, token: &str, body: Value) -> Reply {
        self.call("POST", path, token, Some(body)).await
    }

    pub async fn put(&self, path: &str, token: &str, body: Value) -> Reply {
        self.call("PUT", path, token, Some(body)).await
    }

    pub async fn delete(&self, path: &str, token: &str) -> Reply {
        self.call("DELETE", path, token, None).await
    }

    pub fn invite(&self, uses: u32) -> String {
        self.db.run_blocking(|conn| invites::create(conn, None, Some(uses), None)).unwrap()
    }

    pub fn uses(&self, code: &str) -> i64 {
        let all = self.db.run_blocking(invites::list).unwrap();
        all.iter().find(|invite| invite.code == code).unwrap().uses
    }

    pub async fn register(&self, username: &str, code: &str) -> Reply {
        let body = json!({ "username": username, "password": PASSWORD, "inviteCode": code });
        self.post("/api/auth/register", "", body).await
    }

    /// Creates an account and returns its session token.
    pub async fn user(&self) -> String {
        let name = format!("user_{}", self.users.fetch_add(1, Ordering::Relaxed));
        self.register(&name, &self.invite(1)).await.expect(200).token()
    }

    pub async fn meal(&self, token: &str, eaten_at: &str, ingredients: &[&str]) -> Reply {
        let items: Vec<Value> = ingredients.iter().map(|name| json!({ "name": name })).collect();
        let body = json!({ "mealType": "DINNER", "eatenAt": eaten_at, "ingredients": items });
        self.post("/api/meals", token, body).await.expect(201)
    }

    pub async fn stool(&self, token: &str, occurred_at: &str, bristol_type: i64) -> Reply {
        let body = json!({ "occurredAt": occurred_at, "bristolTypes": [bristol_type] });
        self.post("/api/stool-entries", token, body).await.expect(201)
    }

    pub async fn vocabulary(&self, token: &str) -> Vec<Value> {
        let reply = self.get("/api/ingredients/all", token).await.expect(200);
        reply.json().as_array().unwrap().clone()
    }

    pub async fn ingredient_id(&self, token: &str, normalized: &str) -> String {
        let all = self.vocabulary(token).await;
        let found = all.iter().find(|i| i["normalizedName"] == normalized).unwrap();
        found["id"].as_str().unwrap().to_owned()
    }
}
