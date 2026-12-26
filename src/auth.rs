use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use jiff::{SignedDuration, Timestamp};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::App;
use crate::db::{new_id, now, timestamp};
use crate::error::{ApiError, ApiResult, Body, Checks};
use crate::visitor::Visitor;
use crate::{demo, invites};

const COOKIE: &str = "fd_session";
const SESSION: SignedDuration = SignedDuration::from_hours(30 * 24);

/// The signed-in account. Taking this as a handler argument is what makes a route
/// require a session, and the only way a handler learns whose data to touch.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    /// Only demo accounts end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demo_ends_at: Option<Timestamp>,
}

impl User {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        let ends: Option<i64> = row.get("expires_at")?;
        Ok(Self {
            id: row.get("id")?,
            username: row.get("username")?,
            demo_ends_at: ends.map(|_| timestamp(row, "expires_at")).transpose()?,
        })
    }
}

impl FromRequestParts<App> for User {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> ApiResult<Self> {
        let denied = || ApiError::unauthorized("Please sign in.");
        let hash = Sha256::digest(token(&parts.headers).ok_or_else(denied)?).to_vec();
        let adds = matches!(parts.method, Method::POST | Method::PUT | Method::PATCH);
        app.db
            .run(move |conn| {
                let user = conn
                    .query_row(
                        "SELECT u.id, u.username, u.expires_at
                         FROM sessions s JOIN users u ON u.id = s.user_id
                         WHERE s.token_hash = ?1 AND s.expires_at > ?2",
                        params![hash, now()],
                        User::from_row,
                    )
                    .optional()?
                    .ok_or_else(denied)?;
                if adds && user.demo_ends_at.is_some() {
                    demo::ensure_space(conn, &user.id)?;
                }
                Ok(user)
            })
            .await
    }
}

/// Browsers send the cookie. The Authorization header is for curl and scripts.
fn token(headers: &HeaderMap) -> Option<&str> {
    let cookie = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == COOKIE).then_some(value));
    let bearer = || headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ");
    cookie.filter(|t| !t.is_empty()).or_else(bearer)
}

/// HttpOnly keeps the token away from scripts; SameSite=Lax keeps it off cross-site
/// POSTs. Secure is added whenever the browser reached us over HTTPS, which a reverse
/// proxy reports in X-Forwarded-Proto.
fn cookie(headers: &HeaderMap, value: &str, max_age: i64) -> String {
    let https = headers.get("x-forwarded-proto").is_some_and(|proto| proto == "https");
    let secure = if https { "; Secure" } else { "" };
    format!("{COOKIE}={value}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

pub fn start_session(
    conn: &Connection,
    user_id: &str,
    lifetime: SignedDuration,
) -> ApiResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(ApiError::internal)?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let now = now();
    conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", [now])?;
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        params![Sha256::digest(&token).to_vec(), user_id, now + lifetime.as_micros() as i64],
    )?;
    Ok(token)
}

pub fn signed_in(
    headers: &HeaderMap,
    user: User,
    token: &str,
    lifetime: SignedDuration,
) -> Response {
    let cookie = cookie(headers, token, lifetime.as_secs());
    ([(header::SET_COOKIE, cookie)], Json(user)).into_response()
}

pub fn hash_password(password: &str) -> ApiResult<String> {
    let hash = Argon2::default().hash_password(password.as_bytes()).map_err(ApiError::internal)?;
    Ok(hash.to_string())
}

/// Accounts brought over from the Kotlin version have bcrypt hashes, which are replaced
/// at the next sign-in.
fn is_legacy(hash: &str) -> bool {
    hash.starts_with("$2")
}

fn verify_password(password: &str, hash: &str) -> bool {
    if is_legacy(hash) {
        return bcrypt::verify(password, hash).unwrap_or(false);
    }
    PasswordHash::new(hash)
        .is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}

/// Hashing is deliberately slow and takes about 19 MiB each time, so the number running
/// at once is capped: a burst of sign-ins queues instead of exhausting a small server.
async fn hashing<T: Send + 'static>(
    app: &App,
    work: impl FnOnce() -> T + Send + 'static,
) -> ApiResult<T> {
    let _permit = app.hashing.acquire().await.map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(work).await.map_err(ApiError::internal)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignupConfig {
    invite_required: bool,
    demo: bool,
}

/// Public: tells the website whether to ask for a code and whether to offer the demo.
pub async fn config(State(app): State<App>) -> Json<SignupConfig> {
    Json(SignupConfig { invite_required: !app.settings.open_signup, demo: app.settings.demo })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    username: String,
    password: String,
    invite_code: Option<String>,
}

pub async fn register(
    State(app): State<App>,
    headers: HeaderMap,
    Body(request): Body<RegisterRequest>,
) -> ApiResult<Response> {
    let RegisterRequest { username, password, invite_code } = request;
    let invite = invite_code.unwrap_or_default();

    let mut checks = Checks::default();
    checks.require(!username.trim().is_empty(), "username", "Username is required");
    checks.require(
        (3..=32).contains(&username.chars().count()),
        "username",
        "Username must be 3-32 characters",
    );
    checks.require(
        username.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
        "username",
        "Username may only contain letters, numbers, dots, underscores and hyphens",
    );
    checks.require(!password.trim().is_empty(), "password", "Password is required");
    checks.require(
        (8..=128).contains(&password.chars().count()),
        "password",
        "Password must be 8-128 characters",
    );
    if !app.settings.open_signup {
        checks.require(!invite.trim().is_empty(), "inviteCode", "An invitation code is required");
    }
    checks.finish()?;

    // The code is checked before anything expensive, and before the username, so that
    // a stranger without one can neither burn CPU nor learn which names exist.
    let invite = (!app.settings.open_signup).then(|| invites::normalize(&invite));
    let username = username.to_lowercase();
    let (code, name) = (invite.clone(), username.clone());
    app.db
        .run(move |conn| {
            if let Some(code) = code {
                invites::find_usable(conn, &code)?;
            }
            ensure_available(conn, &name)
        })
        .await?;

    let password_hash = hashing(&app, move || hash_password(&password)).await??;

    // Claiming the code and creating the account share one transaction: a failure
    // leaves the code unused.
    let (user, token) = app
        .db
        .run(move |conn| {
            ensure_available(conn, &username)?;
            let invite_id = invite.map(|code| invites::claim(conn, &code)).transpose()?;
            let user = User { id: new_id(), username, demo_ends_at: None };
            conn.execute(
                "INSERT INTO users (id, username, password_hash, invite_code_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![user.id, user.username, password_hash, invite_id, now()],
            )?;
            let token = start_session(conn, &user.id, SESSION)?;
            Ok((user, token))
        })
        .await?;
    Ok(signed_in(&headers, user, &token, SESSION))
}

fn ensure_available(conn: &Connection, username: &str) -> ApiResult<()> {
    let taken: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM users WHERE username = ?1)",
        [username],
        |row| row.get(0),
    )?;
    if taken { Err(ApiError::conflict("That username is already taken.")) } else { Ok(()) }
}

#[derive(Deserialize)]
pub struct LoginRequest {
    username: String,
    password: String,
}

pub async fn login(
    State(app): State<App>,
    visitor: Visitor,
    headers: HeaderMap,
    Body(request): Body<LoginRequest>,
) -> ApiResult<Response> {
    let LoginRequest { username, password } = request;
    let mut checks = Checks::default();
    checks.require(!username.trim().is_empty(), "username", "Username is required");
    checks.require(!password.is_empty(), "password", "Password is required");
    checks.finish()?;
    app.wrong_passwords.attempt(visitor, "Too many wrong passwords.")?;

    let username = username.trim().to_lowercase();
    let found = app
        .db
        .run(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT id, username, password_hash, expires_at FROM users WHERE username = ?1",
                    [username],
                    |row| Ok((User::from_row(row)?, row.get::<_, String>("password_hash")?)),
                )
                .optional()?)
        })
        .await?;

    let (user, upgrade) = hashing(&app, move || -> ApiResult<_> {
        match found {
            Some((user, hash)) if verify_password(&password, &hash) => {
                let upgrade = is_legacy(&hash).then(|| hash_password(&password)).transpose()?;
                Ok(Some((user, upgrade.map(|new| (hash, new)))))
            }
            Some(_) => Ok(None),
            None => {
                // Do the same work anyway, so that response time does not reveal which
                // usernames exist.
                hash_password(&password)?;
                Ok(None)
            }
        }
    })
    .await??
    .ok_or_else(|| ApiError::unauthorized("Invalid username or password"))?;
    app.wrong_passwords.forgive(visitor)?;

    let user_id = user.id.clone();
    let token = app
        .db
        .run(move |conn| {
            if let Some((old, new)) = upgrade {
                // Only if unchanged, so this cannot undo a reset made in the meantime.
                conn.execute(
                    "UPDATE users SET password_hash = ?3 WHERE id = ?1 AND password_hash = ?2",
                    [&user_id, &old, &new],
                )?;
            }
            start_session(conn, &user_id, SESSION)
        })
        .await?;
    Ok(signed_in(&headers, user, &token, SESSION))
}

pub async fn logout(State(app): State<App>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = token(&headers) {
        let hash = Sha256::digest(token).to_vec();
        app.db
            .run(move |conn| {
                // Nobody can return to a demo, so it goes with its session.
                conn.execute(
                    "DELETE FROM users WHERE expires_at IS NOT NULL
                     AND id = (SELECT user_id FROM sessions WHERE token_hash = ?1)",
                    [&hash],
                )?;
                conn.execute("DELETE FROM sessions WHERE token_hash = ?1", [&hash])?;
                Ok(())
            })
            .await?;
    }
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&headers, "", 0))]).into_response())
}

pub async fn me(user: User) -> Json<User> {
    Json(user)
}

pub fn has_users(conn: &Connection) -> ApiResult<bool> {
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM users)", [], |row| row.get(0))?)
}

/// Sets a new password and signs the account out everywhere.
pub fn reset_password(conn: &Connection, username: &str, password: &str) -> ApiResult<()> {
    let id: String = conn
        .query_row("SELECT id FROM users WHERE username = ?1", [username.to_lowercase()], |row| {
            row.get(0)
        })
        .optional()?
        .ok_or_else(|| ApiError::not_found("There is no account with that username."))?;
    let hash = hash_password(password)?;
    conn.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", params![hash, id])?;
    conn.execute("DELETE FROM sessions WHERE user_id = ?1", [id])?;
    Ok(())
}
