mod common;

use common::Server;
use serde_json::{Value, json};

async fn search(server: &Server, token: &str, query: &str) -> Vec<String> {
    let found = server.get(&format!("/api/ingredients?{query}"), token).await.expect(200).json();
    let names = found.as_array().unwrap().iter();
    names.map(|i| i["name"].as_str().unwrap().to_owned()).collect()
}

async fn create(server: &Server, token: &str, name: &str) -> String {
    server.post("/api/ingredients", token, json!({ "name": name })).await.expect(200).id()
}

async fn rename(server: &Server, token: &str, id: &str, name: &str) -> common::Reply {
    let path = format!("/api/ingredients/{id}");
    server.call("PATCH", &path, token, Some(json!({ "name": name }))).await
}

#[tokio::test]
async fn spellings_in_one_meal_collapse_and_keep_the_first_note() {
    let server = Server::new();
    let token = server.user().await;
    let body = json!({
        "mealType": "LUNCH",
        "eatenAt": "2026-01-10T12:00:00Z",
        "ingredients": [
            { "name": "Olive Oil", "quantityNote": " 1 tbsp " },
            { "name": "  olive   oil. ", "quantityNote": "2 tbsp" },
            { "name": "Tomato" }
        ]
    });
    let meal = server.post("/api/meals", &token, body).await.expect(201).json();
    assert_eq!(meal["ingredients"].as_array().unwrap().len(), 2);
    assert_eq!(meal["ingredients"][0]["ingredient"]["name"], "Olive Oil");
    assert_eq!(meal["ingredients"][0]["quantityNote"], "1 tbsp");
    assert_eq!(server.vocabulary(&token).await.len(), 2);
}

#[tokio::test]
async fn a_later_meal_reuses_the_ingredient_as_first_typed() {
    let server = Server::new();
    let token = server.user().await;
    let first = server.meal(&token, "2026-01-10T19:00:00Z", &["Garlic"]).await.json();
    let second = server.meal(&token, "2026-01-11T19:00:00Z", &["  GARLIC "]).await.json();
    assert_eq!(first["ingredients"], second["ingredients"]);
    let all = server.vocabulary(&token).await;
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["name"], "Garlic");
    assert_eq!(all[0]["mealCount"], 2);
    assert_eq!(all[0]["lastUsedAt"], "2026-01-11T19:00:00Z");
}

#[tokio::test]
async fn autocomplete_matches_prefixes_substrings_and_typos() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-01-10T19:00:00Z", &["Tomato", "Cheddar cheese", "Basil"]).await;
    assert_eq!(search(&server, &token, "q=tom").await, ["Tomato"]);
    assert_eq!(search(&server, &token, "q=cheese").await, ["Cheddar cheese"]);
    assert_eq!(search(&server, &token, "q=tomatoe").await, ["Tomato"]);
    // Wildcards in SQL's LIKE are ordinary characters here.
    assert!(search(&server, &token, "q=%25").await.is_empty());
}

#[tokio::test]
async fn an_empty_search_offers_the_most_used_ingredients() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-01-10T19:00:00Z", &["Apple", "Rice"]).await;
    server.meal(&token, "2026-01-11T19:00:00Z", &["Rice"]).await;
    assert_eq!(search(&server, &token, "").await, ["Rice", "Apple"]);
    assert_eq!(search(&server, &token, "limit=1").await, ["Rice"]);
}

#[tokio::test]
async fn an_ingredient_can_exist_without_a_meal() {
    let server = Server::new();
    let token = server.user().await;
    let id = create(&server, &token, "Paprika").await;
    assert_eq!(create(&server, &token, "  paprika ").await, id);
    let all = server.vocabulary(&token).await;
    assert_eq!((all.len(), &all[0]["mealCount"]), (1, &json!(0)));
    assert_eq!(search(&server, &token, "q=pap").await, ["Paprika"]);
}

#[tokio::test]
async fn renaming_keeps_the_meals_that_used_it() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-02-01T19:00:00Z", &["tomatoe"]).await;
    let id = server.ingredient_id(&token, "tomatoe").await;
    for name in ["tomato", "Tomato"] {
        let renamed = rename(&server, &token, &id, name).await.expect(200).json();
        assert_eq!(renamed["ingredient"]["name"], name);
        assert_eq!(renamed.get("mergedFrom"), None);
    }
    assert_eq!(server.vocabulary(&token).await[0]["mealCount"], 1);
}

#[tokio::test]
async fn renaming_onto_another_ingredient_merges_them() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-02-01T19:00:00Z", &["Zucchini"]).await;
    // This meal lists both, and must still count once.
    server.meal(&token, "2026-02-02T19:00:00Z", &["Courgette", "Zucchini"]).await;
    let id = server.ingredient_id(&token, "zucchini").await;
    let merged = rename(&server, &token, &id, "courgette").await.expect(200).json();
    assert_eq!(merged["ingredient"]["name"], "Courgette");
    assert_eq!(merged["mergedFrom"], "Zucchini");
    let all = server.vocabulary(&token).await;
    assert_eq!((all.len(), &all[0]["mealCount"]), (1, &json!(2)));
}

#[tokio::test]
async fn deleting_a_used_ingredient_needs_confirmation() {
    let server = Server::new();
    let token = server.user().await;
    let meal = server.meal(&token, "2026-02-01T19:00:00Z", &["Anchovy", "Rice"]).await.id();
    let id = server.ingredient_id(&token, "anchovy").await;
    let path = format!("/api/ingredients/{id}");
    let refusal = server.delete(&path, &token).await.expect(409).json();
    assert!(refusal["detail"].as_str().unwrap().contains("1 meal."));
    server.delete(&format!("{path}?force=true"), &token).await.expect(204);
    let meal = server.get(&format!("/api/meals/{meal}"), &token).await.expect(200).json();
    assert_eq!(meal["ingredients"].as_array().unwrap().len(), 1);

    let unused = create(&server, &token, "Mistake").await;
    server.delete(&format!("/api/ingredients/{unused}"), &token).await.expect(204);
}

#[tokio::test]
async fn blank_and_overlong_names_are_rejected() {
    let server = Server::new();
    let token = server.user().await;
    let id = create(&server, &token, "Valid").await;
    rename(&server, &token, &id, "   ").await.expect_field_error("name");
    rename(&server, &token, &id, "...").await.expect(400);
    rename(&server, &token, &id, &"x".repeat(81)).await.expect_field_error("name");
    server.post("/api/ingredients", &token, json!({})).await.expect_field_error("name");
}

#[tokio::test]
async fn ingredients_are_invisible_to_other_users() {
    let server = Server::new();
    let (alice, bob) = (server.user().await, server.user().await);
    let id = create(&server, &alice, "Alice's saffron").await;
    assert!(search(&server, &bob, "q=alice").await.is_empty());
    rename(&server, &bob, &id, "Stolen").await.expect(404);
    server.delete(&format!("/api/ingredients/{id}?force=true"), &bob).await.expect(404);
    let all: Vec<Value> = server.vocabulary(&alice).await;
    assert_eq!(all[0]["name"], "Alice's saffron");
}
