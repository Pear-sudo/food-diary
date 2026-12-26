mod common;

use common::{Reply, Server};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

const RANGE: &str = "from=2026-01-01T00:00:00Z&to=2026-07-01T00:00:00Z";

fn hours_from_now(hours: i64) -> String {
    (Timestamp::now() + SignedDuration::from_hours(hours)).to_string()
}

async fn symptom(server: &Server, token: &str, occurred_at: &str) -> Reply {
    let body = json!({ "occurredAt": occurred_at, "symptomType": "BLOATING", "severity": 2 });
    server.post("/api/symptom-entries", token, body).await.expect(201)
}

async fn timeline(server: &Server, token: &str) -> Vec<Value> {
    let reply = server.get(&format!("/api/timeline?{RANGE}"), token).await.expect(200);
    reply.json().as_array().unwrap().clone()
}

#[tokio::test]
async fn a_meal_can_be_corrected_and_deleted() {
    let server = Server::new();
    let token = server.user().await;
    let path = format!(
        "/api/meals/{}",
        server.meal(&token, "2026-04-01T12:00:00Z", &["Rice", "Anchovy"]).await.id()
    );
    let body = json!({
        "mealType": "LUNCH",
        "eatenAt": "2026-04-01T19:30:00.000Z",
        "notes": "  remembered the egg ",
        "ingredients": [{ "name": "Rice" }, { "name": "Egg" }]
    });
    server.put(&path, &token, body).await.expect(200);
    let meal = server.get(&path, &token).await.expect(200).json();
    assert_eq!(meal["mealType"], "LUNCH");
    assert_eq!(meal["eatenAt"], "2026-04-01T19:30:00Z");
    assert_eq!(meal["notes"], "remembered the egg");
    assert_eq!(meal["ingredients"][0]["ingredient"]["name"], "Egg");
    assert_eq!(meal["ingredients"].as_array().unwrap().len(), 2);
    // Anchovy is off the meal but still known.
    assert_eq!(server.vocabulary(&token).await.len(), 3);

    server.delete(&path, &token).await.expect(204);
    server.get(&path, &token).await.expect(404);
    server.delete(&path, &token).await.expect(404);
}

#[tokio::test]
async fn a_stool_entry_can_be_corrected_and_deleted() {
    let server = Server::new();
    let token = server.user().await;
    let id = server.stool(&token, "2026-04-01T08:00:00Z", 4).await.id();
    let path = format!("/api/stool-entries/{id}");
    let body = |kind: i64| {
        json!({
            "occurredAt": "2026-04-01T09:15:00Z", "bristolTypes": [kind],
            "urgency": 4, "hadBlood": true, "notes": "worse than I thought"
        })
    };
    server.put(&path, &token, body(8)).await.expect_field_error("bristolTypes");
    server.put(&path, &token, body(6)).await.expect(200);
    let entry = server.get(&path, &token).await.expect(200).json();
    assert_eq!(entry["bristolTypes"][0]["label"], "Mushy, ragged edges");
    assert_eq!(entry["bristolTypes"][0]["band"], "LOOSE");
    assert_eq!(entry["urgency"], 4);
    assert_eq!(entry["hadBlood"], true);
    server.delete(&path, &token).await.expect(204);
    server.get(&path, &token).await.expect(404);
}

#[tokio::test]
async fn a_stool_entry_can_have_two_types() {
    let server = Server::new();
    let token = server.user().await;
    let body =
        |types: Value| json!({ "occurredAt": "2026-04-01T08:00:00Z", "bristolTypes": types });
    let numbers = |entry: Value| -> Vec<i64> {
        let types = entry["bristolTypes"].as_array().unwrap().clone();
        types.iter().map(|t| t["type"].as_i64().unwrap()).collect()
    };

    // The order they were picked in does not matter.
    let created = server.post("/api/stool-entries", &token, body(json!([6, 3]))).await.expect(201);
    let path = format!("/api/stool-entries/{}", created.id());
    assert_eq!(numbers(created.json()), [3, 6]);
    for (sent, stored) in [(json!([4, 5]), vec![4, 5]), (json!([2, 2]), vec![2])] {
        server.put(&path, &token, body(sent)).await.expect(200);
        assert_eq!(numbers(server.get(&path, &token).await.expect(200).json()), stored);
    }
    for invalid in [json!([]), json!([3, 4, 5]), json!([4, 8])] {
        server.put(&path, &token, body(invalid.clone())).await.expect_field_error("bristolTypes");
        server
            .post("/api/stool-entries", &token, body(invalid))
            .await
            .expect_field_error("bristolTypes");
    }
}

#[tokio::test]
async fn one_abnormal_type_of_two_is_enough_for_insights() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-03-01T08:00:00Z", &["Rice"]).await;
    server.meal(&token, "2026-03-10T08:00:00Z", &["Rice"]).await;
    for (at, types) in [("2026-03-02T08:00:00Z", [4, 5]), ("2026-03-11T08:00:00Z", [3, 4])] {
        let body = json!({ "occurredAt": at, "bristolTypes": types });
        server.post("/api/stool-entries", &token, body).await.expect(201);
    }
    let found = server.get(&format!("/api/insights?{RANGE}"), &token).await.expect(200).json();
    assert_eq!(found["baselineRatePercent"], 50);
    assert_eq!(found["stoolEntriesAnalysed"], 2);
    let buckets = found["bristolDistribution"].as_array().unwrap();
    let counts: Vec<_> = buckets.iter().map(|b| b["count"].as_i64().unwrap()).collect();
    assert_eq!(counts, [0, 0, 1, 2, 1, 0, 0]);

    let csv = server.get(&format!("/api/export/diary.csv?{RANGE}"), &token).await.expect(200);
    assert!(csv.text().contains("Bristol 4 + 5 — Smooth and soft / Soft blobs"));
}

#[tokio::test]
async fn a_symptom_can_be_corrected_and_deleted() {
    let server = Server::new();
    let token = server.user().await;
    let path = format!(
        "/api/symptom-entries/{}",
        symptom(&server, &token, "2026-04-01T10:00:00Z").await.id()
    );
    let body = json!({
        "occurredAt": "2026-04-01T11:00:00Z", "symptomType": "ABDOMINAL_PAIN", "severity": 5
    });
    server.put(&path, &token, body).await.expect(200);
    let entry = server.get(&path, &token).await.expect(200).json();
    assert_eq!((&entry["label"], &entry["severity"]), (&json!("Abdominal pain"), &json!(5)));
    server.delete(&path, &token).await.expect(204);
    server.get(&path, &token).await.expect(404);
}

#[tokio::test]
async fn invalid_entries_are_rejected_field_by_field() {
    let server = Server::new();
    let token = server.user().await;
    let at = "2026-01-10T08:00:00Z";
    for kind in [0, 8] {
        let body = json!({ "occurredAt": at, "bristolTypes": [kind] });
        server.post("/api/stool-entries", &token, body).await.expect_field_error("bristolTypes");
    }
    let body = json!({ "occurredAt": at, "symptomType": "GAS", "severity": 6 });
    server.post("/api/symptom-entries", &token, body).await.expect_field_error("severity");
    let body = json!({ "occurredAt": at, "symptomType": "JOY", "severity": 1 });
    server.post("/api/symptom-entries", &token, body).await.expect_field_error("symptomType");
    let body = json!({ "mealType": "LUNCH", "eatenAt": at, "ingredients": [] });
    server.post("/api/meals", &token, body).await.expect_field_error("ingredients");
    let body = json!({ "mealType": "LUNCH", "eatenAt": at, "ingredients": [{ "name": " " }] });
    server.post("/api/meals", &token, body).await.expect_field_error("ingredients[0].name");
    let reply = server.post("/api/meals", &token, json!({ "mealType": "BRUNCH" })).await;
    assert_eq!(reply.expect(400).json()["title"], "Malformed request");
    server.get("/api/meals?from=yesterday", &token).await.expect(400);
    server.get(&format!("/api/meals?from={at}&to={at}"), &token).await.expect(400);
}

#[tokio::test]
async fn a_failed_meal_leaves_nothing_behind() {
    let server = Server::new();
    let token = server.user().await;
    // "..." passes the length checks, but is blank once normalised.
    let body = json!({
        "mealType": "LUNCH", "eatenAt": "2026-01-10T08:00:00Z",
        "ingredients": [{ "name": "Rice" }, { "name": "..." }]
    });
    server.post("/api/meals", &token, body).await.expect(400);
    assert!(server.vocabulary(&token).await.is_empty());
    assert!(timeline(&server, &token).await.is_empty());
}

#[tokio::test]
async fn nothing_can_be_dated_in_the_future() {
    let server = Server::new();
    let token = server.user().await;
    let future = hours_from_now(12);
    let stool = json!({ "occurredAt": future, "bristolTypes": [4] });
    let meal = json!({
        "mealType": "LUNCH", "eatenAt": future, "ingredients": [{ "name": "Rice" }]
    });
    let symptom = json!({ "occurredAt": future, "symptomType": "GAS", "severity": 2 });
    server.post("/api/meals", &token, meal).await.expect_field_error("eatenAt");
    server.post("/api/stool-entries", &token, stool.clone()).await.expect_field_error("occurredAt");
    server.post("/api/symptom-entries", &token, symptom).await.expect_field_error("occurredAt");

    // A clock running slightly fast is not an error, but an edit is checked as well.
    let soon = (Timestamp::now() + SignedDuration::from_mins(2)).to_string();
    let id = server.stool(&token, &soon, 4).await.id();
    let path = format!("/api/stool-entries/{id}");
    server.put(&path, &token, stool).await.expect_field_error("occurredAt");
}

#[tokio::test]
async fn the_timeline_is_ordered_by_when_things_happened() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-05-10T19:00:00Z", &["Rice"]).await;
    server.meal(&token, "2026-05-07T08:00:00Z", &["Oats"]).await;
    server.stool(&token, "2026-05-09T12:00:00Z", 4).await;
    symptom(&server, &token, "2026-05-08T10:00:00Z").await;
    let events = timeline(&server, &token).await;
    let order: Vec<_> = events
        .iter()
        .map(|e| (e["occurredAt"].as_str().unwrap(), e["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        order,
        [
            ("2026-05-10T19:00:00Z", "MEAL"),
            ("2026-05-09T12:00:00Z", "STOOL"),
            ("2026-05-08T10:00:00Z", "SYMPTOM"),
            ("2026-05-07T08:00:00Z", "MEAL"),
        ]
    );
    assert_eq!(events[1]["stool"]["bristolTypes"][0]["type"], 4);
    assert_eq!(events[1].get("meal"), None);
    let logged: Timestamp = events[0]["loggedAt"].as_str().unwrap().parse().unwrap();
    assert!(logged > "2026-05-10T19:00:00Z".parse().unwrap());
}

#[tokio::test]
async fn entries_at_the_same_moment_show_the_last_written_first() {
    let server = Server::new();
    let token = server.user().await;
    let moment = "2026-05-10T13:00:00Z";
    server.meal(&token, moment, &["Rice"]).await;
    server.stool(&token, moment, 4).await;
    symptom(&server, &token, moment).await;
    let events = timeline(&server, &token).await;
    let kinds: Vec<_> = events.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["SYMPTOM", "STOOL", "MEAL"]);
}

#[tokio::test]
async fn an_entry_already_in_the_future_stays_visible() {
    let server = Server::new();
    let token = server.user().await;
    server.stool(&token, &hours_from_now(-1), 4).await;
    // Written by a device with a badly wrong clock, say. Hidden, it could not be fixed.
    let future: Timestamp = hours_from_now(5 * 24).parse().unwrap();
    server
        .db
        .run_blocking(|conn| {
            let micros = [future.as_microsecond()];
            Ok(conn.execute("UPDATE stool_entries SET occurred_at = ?1", micros)?)
        })
        .unwrap();
    let events = server.get("/api/timeline", &token).await.expect(200).json();
    assert_eq!(events.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn entries_belong_to_one_user_only() {
    let server = Server::new();
    let (alice, bob) = (server.user().await, server.user().await);
    let at = "2026-04-01T08:00:00Z";
    let meal = json!({ "mealType": "SNACK", "eatenAt": at, "ingredients": [{ "name": "Rice" }] });
    let stool = json!({ "occurredAt": at, "bristolTypes": [1] });
    let ill = json!({ "occurredAt": at, "symptomType": "GAS", "severity": 1 });
    let entries = [
        (format!("/api/meals/{}", server.meal(&alice, at, &["Salmon"]).await.id()), meal),
        (format!("/api/stool-entries/{}", server.stool(&alice, at, 4).await.id()), stool),
        (format!("/api/symptom-entries/{}", symptom(&server, &alice, at).await.id()), ill),
    ];
    for (path, body) in entries {
        let before = server.get(&path, &alice).await.expect(200).json();
        server.get(&path, &bob).await.expect(404);
        server.put(&path, &bob, body).await.expect(404);
        server.delete(&path, &bob).await.expect(404);
        assert_eq!(server.get(&path, &alice).await.expect(200).json(), before);
    }
    assert!(timeline(&server, &bob).await.is_empty());
    assert!(server.vocabulary(&bob).await.is_empty());
}

#[tokio::test]
async fn reference_lists_are_not_mistaken_for_entry_ids() {
    let server = Server::new();
    let token = server.user().await;
    let scale = server.get("/api/stool-entries/scale", &token).await.expect(200).json();
    let bands: Vec<_> = scale.as_array().unwrap().iter().map(|t| t["band"].clone()).collect();
    assert_eq!(bands.len(), 7);
    assert_eq!(
        (&bands[0], &bands[3], &bands[6]),
        (&json!("CONSTIPATED"), &json!("NORMAL"), &json!("LOOSE"))
    );
    let types = server.get("/api/symptom-entries/types", &token).await.expect(200).json();
    assert_eq!(types[1], json!({ "value": "ABDOMINAL_PAIN", "label": "Abdominal pain" }));
}

#[tokio::test]
async fn insights_compare_each_ingredient_with_the_overall_rate() {
    let server = Server::new();
    let token = server.user().await;
    // Chilli is followed by trouble 24 hours later. Four hours later is too soon to count.
    for day in ["01", "08", "15"] {
        server.meal(&token, &format!("2026-03-{day}T19:00:00Z"), &["Chilli", "Rice"]).await;
        server.stool(&token, &format!("2026-03-{day}T23:00:00Z"), 4).await;
    }
    for day in ["02", "09", "16"] {
        server.stool(&token, &format!("2026-03-{day}T19:00:00Z"), 6).await;
    }
    for day in ["04", "11", "18"] {
        server.meal(&token, &format!("2026-03-{day}T19:00:00Z"), &["Rice"]).await;
        server.stool(&token, &format!("2026-03-{day}T23:00:00Z"), 7).await;
    }
    server.meal(&token, "2026-03-25T08:00:00Z", &["Rye bread"]).await;

    let found = server.get(&format!("/api/insights?{RANGE}"), &token).await.expect(200).json();
    assert_eq!(found["mealsAnalysed"], 7);
    assert_eq!(found["stoolEntriesAnalysed"], 9);
    // 3 of 7 meals. Rye bread is missing because one meal says nothing.
    assert_eq!(found["baselineRatePercent"], 43);
    assert_eq!(
        found["correlations"],
        json!([
            {
                "ingredientName": "Chilli", "mealCount": 3, "followedByAbnormal": 3,
                "ratePercent": 100, "baselineRatePercent": 43, "lift": 2.33
            },
            {
                "ingredientName": "Rice", "mealCount": 6, "followedByAbnormal": 3,
                "ratePercent": 50, "baselineRatePercent": 43, "lift": 1.17
            }
        ])
    );
    let counts: Vec<_> = found["bristolDistribution"]
        .as_array()
        .unwrap()
        .iter()
        .map(|bucket| bucket["count"].as_i64().unwrap())
        .collect();
    assert_eq!(counts, [0, 0, 0, 3, 0, 3, 3]);
}

#[tokio::test]
async fn csv_uses_the_requested_time_zone() {
    let server = Server::new();
    let token = server.user().await;
    // 02:30 UTC is 21:30 the previous day in New York.
    server.stool(&token, "2026-01-10T02:30:00Z", 4).await;
    server.meal(&token, "2026-01-12T17:00:00Z", &["Rice", "Egg"]).await;
    let path = format!("/api/export/diary.csv?{RANGE}&timeZone=America/New_York");
    let reply = server.get(&path, &token).await.expect(200);
    assert_eq!(
        reply.headers["content-disposition"],
        "attachment; filename=\"food-diary-20251231-20260630.csv\""
    );
    assert_eq!(
        reply.text(),
        "Date,Time,Type,Summary,Detail,Notes\r\n\
         2026-01-09,21:30,Stool,Bristol 4 — Smooth and soft,,\r\n\
         2026-01-12,12:00,Meal,Dinner — 2 ingredients,\"Egg, Rice\",\r\n"
    );
    server.get("/api/export/diary.csv?timeZone=Mars/Base", &token).await.expect(400);
}

#[tokio::test]
async fn pdf_export_is_a_pdf() {
    let server = Server::new();
    let token = server.user().await;
    server.meal(&token, "2026-01-10T12:00:00Z", &["Rice"]).await;
    let reply = server.get(&format!("/api/export/diary.pdf?{RANGE}"), &token).await.expect(200);
    assert_eq!(reply.headers["content-type"], "application/pdf");
    assert!(reply.bytes.starts_with(b"%PDF-"));
}
