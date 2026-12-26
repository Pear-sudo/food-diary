//! Demo accounts: created with one click, filled with sample data and deleted after a day.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use jiff::civil::{Date, time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};
use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::App;
use crate::auth::{self, User};
use crate::db::{new_id, now};
use crate::error::{ApiError, ApiResult, Body};
use crate::visitor::Visitor;
use crate::{ingredients, invites};

const LIFETIME: SignedDuration = SignedDuration::from_hours(24);
/// Demos at the same time, and rows in each, so that they cannot fill the disk.
const MAX_DEMOS: i64 = 500;
const MAX_ROWS: i64 = 1000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoRequest {
    /// The visitor's, so that breakfast is in their morning.
    time_zone: String,
}

pub async fn start(
    State(app): State<App>,
    visitor: Visitor,
    headers: HeaderMap,
    Body(request): Body<DemoRequest>,
) -> ApiResult<Response> {
    if !app.settings.demo {
        return Err(ApiError::not_found("There is no demo here."));
    }
    app.demos.attempt(visitor, "You have started many demos today.")?;
    let zone = TimeZone::get(&request.time_zone).unwrap_or(TimeZone::UTC);
    let (user, token) = app
        .db
        .run(move |conn| {
            delete_expired(conn)?;
            let sql = "SELECT count(*) FROM users WHERE expires_at IS NOT NULL";
            let demos: i64 = conn.query_row(sql, [], |row| row.get(0))?;
            if demos >= MAX_DEMOS {
                return Err(ApiError::too_many_requests(
                    "Many people are trying the demo right now. Please come back later.",
                ));
            }
            let user = create(conn, Timestamp::now(), &zone)?;
            let token = auth::start_session(conn, &user.id, LIFETIME)?;
            Ok((user, token))
        })
        .await?;
    Ok(auth::signed_in(&headers, user, &token, LIFETIME))
}

pub fn delete_expired(conn: &Connection) -> ApiResult<()> {
    conn.execute("DELETE FROM users WHERE expires_at <= ?1", [now()])?;
    Ok(())
}

pub fn ensure_space(conn: &Connection, user_id: &str) -> ApiResult<()> {
    let rows: i64 = conn.query_row(
        "SELECT (SELECT count(*) FROM meals WHERE user_id = ?1)
              + (SELECT count(*) FROM ingredients WHERE user_id = ?1)
              + (SELECT count(*) FROM stool_entries WHERE user_id = ?1)
              + (SELECT count(*) FROM symptom_entries WHERE user_id = ?1)",
        [user_id],
        |row| row.get(0),
    )?;
    if rows >= MAX_ROWS {
        return Err(ApiError::too_many_requests("This demo is full. Delete something first."));
    }
    Ok(())
}

/// The password hash is not one, so nobody can sign in to a demo with a password.
fn create(conn: &Connection, now: Timestamp, zone: &TimeZone) -> ApiResult<User> {
    let ends = now + LIFETIME;
    let user = User {
        id: new_id(),
        username: format!("demo-{}", invites::random_code(10)?.to_lowercase()),
        demo_ends_at: Some(ends),
    };
    conn.execute(
        "INSERT INTO users (id, username, password_hash, created_at, expires_at)
         VALUES (?1, ?2, 'none', ?3, ?4)",
        params![user.id, user.username, now.as_microsecond(), ends.as_microsecond()],
    )?;
    fill(conn, &user.id, now, zone)?;
    Ok(user)
}

const DAYS: i64 = 28;

/// Dinners with onion and garlic, by how many days ago. All but `HARMLESS` are followed by a
/// bad next day, which is the pattern the insights page should find. The days are
/// chosen so that the repeating menus below make nothing else look suspicious.
const ONION_DAYS: [i64; 6] = [25, 20, 16, 10, 8, 3];
const HARMLESS: i64 = 20;
/// A bad morning without onion, because a real diary is never that tidy.
const CONSTIPATED: i64 = 6;

const BREAKFASTS: [&[&str]; 4] = [
    &["Oats", "Banana", "Almond milk"],
    &["Sourdough bread", "Eggs", "Butter"],
    &["Yoghurt", "Blueberries", "Honey"],
    &["Oats", "Blueberries", "Almond milk"],
];
const LUNCHES: [&[&str]; 5] = [
    &["Rice", "Chicken", "Cucumber", "Soy sauce"],
    &["Sourdough bread", "Cheddar", "Tomato"],
    &["Potatoes", "Eggs", "Spinach"],
    &["Rice noodles", "Tofu", "Carrot", "Soy sauce"],
    &["Lettuce", "Tuna", "Tomato", "Olive oil"],
];
const DINNERS: [&[&str]; 6] = [
    &["Salmon", "Potatoes", "Green beans"],
    &["Pasta", "Tomato", "Olive oil", "Parmesan"],
    &["Chicken", "Rice", "Carrot"],
    &["Beef", "Potatoes", "Spinach"],
    &["Tofu", "Rice", "Bell pepper", "Soy sauce"],
    &["Eggs", "Spinach", "Cheddar"],
];
const ONION_DINNERS: [&[&str]; 3] = [
    &["Pasta", "Tomato", "Onion", "Garlic", "Beef"],
    &["Chicken", "Rice", "Onion", "Garlic"],
    &["Onion", "Beef", "Cheddar", "Potatoes"],
];
const SNACKS: [&[&str]; 4] =
    [&["Yoghurt"], &["Dark chocolate", "Almonds"], &["Banana"], &["Carrot", "Hummus"]];

fn fill(conn: &Connection, user_id: &str, now: Timestamp, zone: &TimeZone) -> ApiResult<()> {
    let diary =
        Diary { conn, user_id, now, zone, today: now.to_zoned_datetime(zone.clone()).date() };
    let pick = |menu: &[&'static [&'static str]], day: i64| menu[day as usize % menu.len()];

    for ago in 0..DAYS {
        // Moves the times around a little, so that they look written by a person.
        let shift = (ago * 17 % 40) as i8;
        diary.meal(ago, 8, shift, "BREAKFAST", pick(&BREAKFASTS, ago), None)?;
        diary.meal(ago, 12, 15 + shift, "LUNCH", pick(&LUNCHES, ago), None)?;
        if ago % 2 == 0 {
            diary.meal(ago, 16, shift, "SNACK", pick(&SNACKS, ago / 2), None)?;
        }

        if ONION_DAYS.contains(&ago) {
            let note = (ago == 8).then_some("Ate out with friends");
            diary.meal(ago, 19, shift, "DINNER", pick(&ONION_DINNERS, ago), note)?;
            if ago != HARMLESS {
                let severity = 3 + ago % 2;
                diary.symptom(ago, 22, shift, "BLOATING", severity, None)?;
            }
        } else {
            diary.meal(ago, 18, 20 + shift, "DINNER", pick(&DINNERS, ago), None)?;
        }

        let after_onion = ONION_DAYS.contains(&(ago + 1)) && ago + 1 != HARMLESS;
        if after_onion {
            diary.stool(ago, 7, shift, 6, Some(4), None)?;
            diary.symptom(ago, 9, shift, "CRAMPING", 3, None)?;
            if ago % 2 == 1 {
                diary.stool(ago, 11, shift, 7, Some(5), Some("Second time this morning"))?;
            }
        } else if ago == CONSTIPATED {
            diary.stool(ago, 9, shift, 2, None, Some("Hardly drank anything yesterday"))?;
        } else if ago % 5 != 4 {
            diary.stool(ago, 7, shift, 3 + ago % 2, Some(1), None)?;
        }
    }
    Ok(())
}

struct Diary<'a> {
    conn: &'a Connection,
    user_id: &'a str,
    now: Timestamp,
    zone: &'a TimeZone,
    today: Date,
}

impl Diary<'_> {
    /// When it happened and when it was written down, or None if that is still to come today.
    fn times(&self, days_ago: i64, hour: i8, minute: i8) -> ApiResult<Option<(i64, i64)>> {
        let date = self.today.checked_sub(days_ago.days()).map_err(ApiError::internal)?;
        let local = date.to_datetime(time(hour, minute, 0, 0));
        let at = self.zone.to_timestamp(local).map_err(ApiError::internal)?;
        let logged = at + SignedDuration::from_mins(10);
        Ok((logged <= self.now).then_some((at.as_microsecond(), logged.as_microsecond())))
    }

    fn meal(
        &self,
        days_ago: i64,
        hour: i8,
        minute: i8,
        kind: &str,
        names: &[&str],
        notes: Option<&str>,
    ) -> ApiResult<()> {
        let Some((at, logged)) = self.times(days_ago, hour, minute)? else { return Ok(()) };
        let id = new_id();
        self.conn.execute(
            "INSERT INTO meals (id, user_id, meal_type, eaten_at, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, self.user_id, kind, at, notes, logged],
        )?;
        for name in names {
            let ingredient = ingredients::get_or_create(self.conn, self.user_id, name)?;
            self.conn.execute(
                "INSERT INTO meal_ingredients (meal_id, ingredient_id) VALUES (?1, ?2)",
                [&id, &ingredient.id],
            )?;
        }
        Ok(())
    }

    fn stool(
        &self,
        days_ago: i64,
        hour: i8,
        minute: i8,
        bristol_type: i64,
        urgency: Option<i64>,
        notes: Option<&str>,
    ) -> ApiResult<()> {
        let Some((at, logged)) = self.times(days_ago, hour, minute)? else { return Ok(()) };
        self.conn.execute(
            "INSERT INTO stool_entries
             (id, user_id, occurred_at, bristol_type, urgency, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![new_id(), self.user_id, at, bristol_type, urgency, notes, logged],
        )?;
        Ok(())
    }

    fn symptom(
        &self,
        days_ago: i64,
        hour: i8,
        minute: i8,
        kind: &str,
        severity: i64,
        notes: Option<&str>,
    ) -> ApiResult<()> {
        let Some((at, logged)) = self.times(days_ago, hour, minute)? else { return Ok(()) };
        self.conn.execute(
            "INSERT INTO symptom_entries
             (id, user_id, occurred_at, symptom_type, severity, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![new_id(), self.user_id, at, kind, severity, notes, logged],
        )?;
        Ok(())
    }
}
