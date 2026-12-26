mod common;

use axum::body::Body;
use axum::http::{Request, header};
use common::{Reply, Server};
use food_diary::{Settings, demo, invites};
use serde_json::{Value, json};

fn server() -> Server {
    Server::with(Settings { demo: true, ..Default::default() })
}

async fn start_from(server: &Server, address: &str) -> Reply {
    let request = Request::post("/api/auth/demo")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", address)
        .body(Body::from(json!({ "timeZone": "America/New_York" }).to_string()));
    server.send(request.unwrap()).await
}

async fn start(server: &Server) -> Reply {
    start_from(server, "203.0.113.7").await
}

fn count(server: &Server, table: &'static str) -> i64 {
    let sql = format!("SELECT count(*) FROM {table}");
    server.db.run_blocking(|conn| Ok(conn.query_row(&sql, [], |row| row.get(0))?)).unwrap()
}

#[tokio::test]
async fn there_is_no_demo_unless_the_owner_switches_it_on() {
    let server = Server::new();
    assert_eq!(server.get("/api/config", "").await.json()["demo"], false);
    start(&server).await.expect(404);
    assert_eq!(count(&server, "users"), 0);
}

#[tokio::test]
async fn one_request_opens_a_diary_with_a_pattern_to_find() {
    let server = server();
    assert_eq!(server.get("/api/config", "").await.json()["demo"], true);
    let reply = start(&server).await.expect(200);
    assert!(reply.cookie().contains("Max-Age=86400"));
    assert!(reply.json()["demoEndsAt"].is_string());

    let token = reply.token();
    let insights = server.get("/api/insights", &token).await.expect(200).json();
    let found = insights["correlations"].as_array().unwrap();
    let lift = |c: &Value| c["lift"].as_f64().unwrap();
    let mut top = [found[0]["ingredientName"].as_str(), found[1]["ingredientName"].as_str()];
    top.sort();
    assert_eq!(top, [Some("Garlic"), Some("Onion")], "{found:#?}");
    assert!(lift(&found[1]) > 1.9 && lift(&found[2]) < 1.5, "{found:#?}");
    server.meal(&token, "2026-01-05T12:00:00Z", &["Rice"]).await;
}

#[tokio::test]
async fn visitors_get_separate_demos() {
    let server = server();
    let (first, second) = (start(&server).await.token(), start(&server).await.token());
    let meals = server.get("/api/meals", &second).await.json().as_array().unwrap().len();
    let id = server.meal(&first, "2026-12-01T12:00:00Z", &["Something rude"]).await.id();
    server.get(&format!("/api/meals/{id}"), &second).await.expect(404);
    assert_eq!(server.get("/api/meals", &second).await.json().as_array().unwrap().len(), meals);
}

#[tokio::test]
async fn an_expired_demo_is_deleted_and_real_accounts_stay() {
    let server = server();
    let owner = server.user().await;
    server.meal(&owner, "2026-01-05T12:00:00Z", &["Rice"]).await;
    let token = start(&server).await.token();
    server
        .db
        .run_blocking(|conn| {
            conn.execute("UPDATE users SET expires_at = 1 WHERE expires_at IS NOT NULL", [])?;
            demo::delete_expired(conn)
        })
        .unwrap();
    server.get("/api/auth/me", &token).await.expect(401);
    server.get("/api/auth/me", &owner).await.expect(200);
    let left = ["users", "meals", "ingredients", "meal_ingredients", "stool_entries"];
    assert_eq!(left.map(|table| count(&server, table)), [1, 1, 1, 1, 0]);
}

#[tokio::test]
async fn leaving_deletes_a_demo_but_never_a_real_account() {
    let server = server();
    let owner = server.user().await;
    let token = start(&server).await.token();
    server.post("/api/auth/logout", &token, json!({})).await.expect(204);
    assert_eq!((count(&server, "users"), count(&server, "stool_entries")), (1, 0));
    server.post("/api/auth/logout", &owner, json!({})).await.expect(204);
    assert_eq!(count(&server, "users"), 1);
}

#[tokio::test]
async fn demos_are_limited() {
    let server = server();
    for _ in 0..10 {
        start(&server).await.expect(200);
    }
    start(&server).await.expect(429);
    let token = start_from(&server, "198.51.100.1").await.expect(200).token();

    server
        .db
        .run_blocking(|conn| {
            conn.execute(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
                 INSERT INTO symptom_entries
                 SELECT hex(randomblob(16)), u.id, 1, 'GAS', 1, NULL, 1 FROM n, users u",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let meal = json!({ "mealType": "DINNER", "eatenAt": "2026-01-05T12:00:00Z",
                       "ingredients": [{ "name": "Rice" }] });
    server.post("/api/meals", &token, meal).await.expect(429);
    server.get("/api/meals", &token).await.expect(200);
}

#[tokio::test]
async fn nobody_can_sign_in_to_a_demo_with_a_password() {
    let server = server();
    let name = start(&server).await.json()["username"].as_str().unwrap().to_owned();
    for guess in ["none", "password1234"] {
        server.login_from("198.51.100.1", &name, guess).await.expect(401);
    }
    assert!(server.db.run_blocking(invites::list).unwrap().is_empty());
}
