mod common;

use axum::body::Body;
use axum::http::{Request, header};
use common::{PASSWORD, Server};
use food_diary::db::Db;
use food_diary::{Settings, auth, invites};
use serde_json::json;

fn login(username: &str, password: &str) -> serde_json::Value {
    json!({ "username": username, "password": password })
}

#[tokio::test]
async fn registering_sets_a_private_cookie_that_identifies_the_user() {
    let server = Server::new();
    let reply = server.register("alice", &server.invite(1)).await.expect(200);
    assert_eq!(reply.json()["username"], "alice");
    assert!(reply.cookie().contains("; HttpOnly; SameSite=Lax"));

    let request = Request::get("/api/auth/me")
        .header(header::COOKIE, format!("theme=dark; fd_session={}", reply.token()))
        .body(Body::empty())
        .unwrap();
    assert_eq!(server.send(request).await.expect(200).json()["username"], "alice");
}

#[tokio::test]
async fn the_cookie_is_secure_exactly_when_the_browser_used_https() {
    let server = Server::with(Settings { open_signup: true, ..Default::default() });
    for (proto, secure) in [("https", true), ("http", false)] {
        let body = login(&format!("via-{proto}"), PASSWORD);
        let request = Request::post("/api/auth/register")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-proto", proto)
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = server.send(request).await.expect(200);
        assert_eq!(reply.cookie().contains("; Secure"), secure);
    }
}

#[tokio::test]
async fn usernames_differing_only_in_case_are_the_same() {
    let server = Server::new();
    let reply = server.register("CaseUser", &server.invite(1)).await.expect(200);
    assert_eq!(reply.json()["username"], "caseuser");
    server.register("caseuser", &server.invite(1)).await.expect(409);
}

#[tokio::test]
async fn login_needs_the_right_password() {
    let server = Server::new();
    server.register("bob", &server.invite(1)).await.expect(200);
    server.post("/api/auth/login", "", login("Bob", PASSWORD)).await.expect(200);
    server.post("/api/auth/login", "", login("bob", "wrong-password")).await.expect(401);
    server.post("/api/auth/login", "", login("nobody", PASSWORD)).await.expect(401);
}

#[tokio::test]
async fn a_bcrypt_password_still_works_and_is_upgraded_on_sign_in() {
    let server = Server::new();
    server.register("veteran", &server.invite(1)).await.expect(200);
    // "password1234", in the $2a$ form Spring Security writes.
    let old =
        bcrypt::hash_with_result(PASSWORD, 4).unwrap().format_for_version(bcrypt::Version::TwoA);
    server
        .db
        .run_blocking(|conn| Ok(conn.execute("UPDATE users SET password_hash = ?1", [&old])?))
        .unwrap();
    let stored = || {
        let sql = "SELECT password_hash FROM users";
        server
            .db
            .run_blocking(|conn| Ok(conn.query_row(sql, [], |r| r.get::<_, String>(0))?))
            .unwrap()
    };

    server.post("/api/auth/login", "", login("veteran", "wrong-password")).await.expect(401);
    assert_eq!(stored(), old);
    server.post("/api/auth/login", "", login("veteran", PASSWORD)).await.expect(200);
    assert!(stored().starts_with("$argon2id$"));
    server.post("/api/auth/login", "", login("veteran", PASSWORD)).await.expect(200);
    server.post("/api/auth/login", "", login("veteran", "wrong-password")).await.expect(401);
}

#[tokio::test]
async fn logging_out_ends_the_session_on_the_server() {
    let server = Server::new();
    let token = server.user().await;
    server.get("/api/auth/me", &token).await.expect(200);
    server.call("POST", "/api/auth/logout", &token, None).await.expect(204);
    server.get("/api/auth/me", &token).await.expect(401);
}

#[tokio::test]
async fn an_expired_session_is_refused() {
    let server = Server::new();
    let token = server.user().await;
    server
        .db
        .run_blocking(|conn| Ok(conn.execute("UPDATE sessions SET expires_at = 1", [])?))
        .unwrap();
    server.get("/api/auth/me", &token).await.expect(401);
}

#[tokio::test]
async fn session_tokens_are_not_stored_in_the_database() {
    let server = Server::new();
    let token = server.user().await;
    let stored: Vec<u8> = server
        .db
        .run_blocking(|conn| {
            Ok(conn.query_row("SELECT token_hash FROM sessions", [], |r| r.get(0))?)
        })
        .unwrap();
    assert_ne!(stored, token.as_bytes());
    assert_eq!(stored.len(), 32);
}

#[tokio::test]
async fn every_diary_route_needs_a_session() {
    let server = Server::new();
    for path in [
        "/api/auth/me",
        "/api/ingredients",
        "/api/ingredients/all",
        "/api/meals",
        "/api/meals/x",
        "/api/stool-entries",
        "/api/stool-entries/scale",
        "/api/stool-entries/x",
        "/api/symptom-entries",
        "/api/symptom-entries/types",
        "/api/symptom-entries/x",
        "/api/timeline",
        "/api/insights",
        "/api/export/diary.csv",
        "/api/export/diary.pdf",
    ] {
        server.get(path, "").await.expect(401);
        server.get(path, "not-a-real-token").await.expect(401);
    }
}

#[tokio::test]
async fn a_weak_password_is_explained_and_does_not_use_up_the_code() {
    let server = Server::new();
    let code = server.invite(5);
    let body = json!({ "username": "weakpass", "password": "abc", "inviteCode": code });
    server.post("/api/auth/register", "", body).await.expect_field_error("password");
    assert_eq!(server.uses(&code), 0);
}

#[tokio::test]
async fn registration_needs_a_known_code() {
    let server = Server::new();
    server
        .post("/api/auth/register", "", login("no_code", PASSWORD))
        .await
        .expect_field_error("inviteCode");
    server.register("unknown_code", "ZZZZ-ZZZZ").await.expect_field_error("inviteCode");
    assert_eq!(server.get("/api/config", "").await.json()["inviteRequired"], true);
}

#[tokio::test]
async fn open_signup_needs_no_code() {
    let server = Server::with(Settings { open_signup: true, ..Default::default() });
    server.post("/api/auth/register", "", login("anyone", PASSWORD)).await.expect(200);
    assert_eq!(server.get("/api/config", "").await.json()["inviteRequired"], false);
}

#[tokio::test]
async fn a_code_works_only_as_often_as_allowed() {
    let server = Server::new();
    let code = server.invite(2);
    // Case and dashes do not matter.
    server.register("first", &code.to_lowercase().replace('-', "")).await.expect(200);
    server.register("second", &code).await.expect(200);
    server.register("third", &code).await.expect_field_error("inviteCode");
    assert_eq!(server.uses(&code), 2);
}

#[tokio::test]
async fn simultaneous_registrations_cannot_share_the_last_use() {
    let server = Server::new();
    let code = server.invite(1);
    let (a, b, c) = tokio::join!(
        server.register("racer_a", &code),
        server.register("racer_b", &code),
        server.register("racer_c", &code)
    );
    let accepted = [a, b, c].iter().filter(|reply| reply.status == 200).count();
    assert_eq!((accepted, server.uses(&code)), (1, 1));
}

#[tokio::test]
async fn revoked_and_expired_codes_are_refused() {
    let server = Server::new();
    let revoked = server.invite(1);
    server.db.run_blocking(|conn| invites::revoke(conn, &revoked)).unwrap();
    server.register("revoked", &revoked).await.expect_field_error("inviteCode");

    let expired =
        server.db.run_blocking(|conn| invites::create(conn, None, None, Some(1))).unwrap();
    server.register("expired", &expired).await.expect_field_error("inviteCode");
}

#[tokio::test]
async fn a_taken_username_does_not_use_up_the_code() {
    let server = Server::new();
    let code = server.invite(5);
    server.register("duplicate", &code).await.expect(200);
    server.register("duplicate", &code).await.expect(409);
    assert_eq!(server.uses(&code), 1);
}

#[tokio::test]
async fn a_new_diary_has_no_code_until_its_owner_creates_one() {
    let server = Server::new();
    assert!(server.db.run_blocking(invites::list).unwrap().is_empty());
    assert!(!server.db.run_blocking(auth::has_users).unwrap());
    server.register("stranger", "").await.expect_field_error("inviteCode");
    server.register("owner", &server.invite(1)).await.expect(200);
    assert!(server.db.run_blocking(auth::has_users).unwrap());
}

#[tokio::test]
async fn too_many_wrong_passwords_block_only_the_address_they_came_from() {
    let server = Server::new();
    server.register("owner", &server.invite(1)).await.expect(200);
    let (stranger, home) = ("203.0.113.7", "198.51.100.1");

    for _ in 0..10 {
        server.login_from(stranger, "owner", "a-wrong-guess").await.expect(401);
    }
    let reply = server.login_from(stranger, "owner", "a-wrong-guess").await.expect(429);
    assert!(reply.json()["detail"].as_str().unwrap().contains("15 minutes"));
    server.login_from(stranger, "owner", PASSWORD).await.expect(429);
    server.login_from(home, "owner", PASSWORD).await.expect(200);
}

#[tokio::test]
async fn right_passwords_do_not_count_and_do_not_erase_wrong_ones() {
    let server = Server::new();
    server.register("owner", &server.invite(1)).await.expect(200);
    for _ in 0..9 {
        server.login_from("203.0.113.7", "owner", "a-wrong-guess").await.expect(401);
    }
    for _ in 0..12 {
        server.login_from("203.0.113.7", "owner", PASSWORD).await.expect(200);
    }
    server.login_from("203.0.113.7", "owner", "a-wrong-guess").await.expect(401);
    server.login_from("203.0.113.7", "owner", PASSWORD).await.expect(429);
}

#[test]
fn codes_avoid_ambiguous_characters() {
    let code = invites::random_code(2000).unwrap();
    assert!(!code.contains(['0', 'O', '1', 'I', 'L', '8', 'B', 'S', 'Z']));
}

#[tokio::test]
async fn resetting_a_password_replaces_it_and_ends_every_session() {
    let server = Server::new();
    let token = server.register("forgetful", &server.invite(1)).await.expect(200).token();
    server
        .db
        .run_blocking(|conn| auth::reset_password(conn, "forgetful", "a-new-password"))
        .unwrap();
    server.get("/api/auth/me", &token).await.expect(401);
    server.post("/api/auth/login", "", login("forgetful", PASSWORD)).await.expect(401);
    server.post("/api/auth/login", "", login("forgetful", "a-new-password")).await.expect(200);
}

#[tokio::test]
async fn a_backup_is_complete_private_and_never_overwrites() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-01-10T12:00:00Z", &["Rice"]).await;

    let target = server.dir.path().join("backup.db");
    server.db.backup(&target).unwrap();
    assert!(server.db.backup(&target).is_err());

    #[cfg(unix)]
    for file in ["test.db", "test.db-wal", "backup.db"] {
        use std::os::unix::fs::PermissionsExt;
        let mode = server.dir.path().join(file).metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{file}");
    }

    let restored = Db::open(&target).unwrap();
    let meals: i64 = restored
        .run_blocking(|conn| Ok(conn.query_row("SELECT count(*) FROM meals", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(meals, 1);
}

#[tokio::test]
async fn responses_carry_security_headers_and_diary_data_is_never_cached() {
    let server = Server::new();
    let reply = server.get("/api/meals", &server.user().await).await.expect(200);
    assert_eq!(reply.headers["cache-control"], "no-store");
    assert_eq!(reply.headers["x-frame-options"], "DENY");
    assert!(server.get("/", "").await.headers.contains_key("content-security-policy"));
    server.get("/api/unknown", "").await.expect(404);
    server.get("/assets/missing.js", "").await.expect(404);
}
