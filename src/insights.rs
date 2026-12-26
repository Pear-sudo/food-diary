use std::cmp::Reverse;
use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use jiff::{SignedDuration, Timestamp};
use rusqlite::Connection;
use serde::Serialize;

use crate::App;
use crate::auth::User;
use crate::error::{ApiResult, Params};
use crate::meals::{self, Meal};
use crate::range::{Range, RangeParams};
use crate::stool::{self, SCALE, StoolEntry};
use crate::symptoms::{self, SymptomEntry};

/// Serialises with the entry under its own name: `{"kind": "MEAL", "meal": {...}}`.
#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Entry {
    Meal(Meal),
    Stool(StoolEntry),
    Symptom(SymptomEntry),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    kind: &'static str,
    /// When the user says it happened, which is what the feed is ordered by.
    pub occurred_at: Timestamp,
    /// When it was written down. Breaks ties, and marks entries added after the fact.
    logged_at: Timestamp,
    #[serde(flatten)]
    pub entry: Entry,
}

/// Every kind of entry, merged, newest first.
pub fn events(conn: &Connection, user_id: &str, range: Range) -> ApiResult<Vec<Event>> {
    let mut events = Vec::new();
    for meal in meals::in_range(conn, user_id, range)? {
        events.push(Event {
            kind: "MEAL",
            occurred_at: meal.eaten_at,
            logged_at: meal.logged_at,
            entry: Entry::Meal(meal),
        });
    }
    for stool in stool::in_range(conn, user_id, range)? {
        events.push(Event {
            kind: "STOOL",
            occurred_at: stool.occurred_at,
            logged_at: stool.logged_at,
            entry: Entry::Stool(stool),
        });
    }
    for symptom in symptoms::in_range(conn, user_id, range)? {
        events.push(Event {
            kind: "SYMPTOM",
            occurred_at: symptom.occurred_at,
            logged_at: symptom.logged_at,
            entry: Entry::Symptom(symptom),
        });
    }
    events.sort_by_key(|event| Reverse((event.occurred_at, event.logged_at)));
    Ok(events)
}

pub async fn timeline(
    State(app): State<App>,
    user: User,
    Params(params): Params<RangeParams>,
) -> ApiResult<Json<Vec<Event>>> {
    let range = params.try_into()?;
    app.db.run(move |conn| events(conn, &user.id, range).map(Json)).await
}

/// Typical transit time: trouble shows up hours to a couple of days after eating.
const WINDOW_FROM_HOURS: i64 = 6;
const WINDOW_TO_HOURS: i64 = 48;

/// Below this many meals the rate is noise, so the ingredient is left out.
const MIN_MEALS: usize = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Correlation {
    pub ingredient_name: String,
    pub meal_count: usize,
    pub followed_by_abnormal: usize,
    pub rate_percent: i64,
    baseline_rate_percent: i64,
    /// The ingredient's rate over the overall rate. Above 1.0 means it precedes trouble
    /// more often than average.
    pub lift: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    /// An entry with two types is counted under each.
    bristol_type: i64,
    label: &'static str,
    count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Insights {
    pub meals_analysed: usize,
    pub stool_entries_analysed: usize,
    pub baseline_rate_percent: i64,
    minimum_meals_for_inclusion: usize,
    pub window_from_hours: i64,
    pub window_to_hours: i64,
    pub correlations: Vec<Correlation>,
    bristol_distribution: Vec<Bucket>,
}

fn percent(rate: f64) -> i64 {
    (rate * 100.0).round() as i64
}

/// For each ingredient, how often a meal containing it was followed 6 to 48 hours later
/// by an entry with any type outside the normal ones, compared with all meals.
///
/// A plain descriptive statistic on purpose. It says nothing about causes, and the UI
/// says so.
pub fn analyse(conn: &Connection, user_id: &str, range: Range) -> ApiResult<Insights> {
    let window_from = SignedDuration::from_hours(WINDOW_FROM_HOURS);
    let window_to = SignedDuration::from_hours(WINDOW_TO_HOURS);

    let meals = meals::in_range(conn, user_id, range)?;
    // Reaches past the end of the range, so that a meal on the last day can still be
    // matched with what followed it.
    let to = range.to.saturating_add(window_to).unwrap_or(Timestamp::MAX);
    let stools = stool::in_range(conn, user_id, Range { to, ..range })?;

    let abnormal: Vec<Timestamp> =
        stools.iter().filter(|s| s.is_abnormal()).map(|s| s.occurred_at).collect();

    let mut total_hits = 0;
    let mut by_ingredient: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for meal in &meals {
        let followed = abnormal.iter().any(|time| {
            let gap = time.duration_since(meal.eaten_at);
            gap >= window_from && gap < window_to
        });
        total_hits += usize::from(followed);
        for item in &meal.ingredients {
            let (count, hits) = by_ingredient.entry(&item.ingredient.name).or_default();
            *count += 1;
            *hits += usize::from(followed);
        }
    }
    let baseline = if meals.is_empty() { 0.0 } else { total_hits as f64 / meals.len() as f64 };

    let mut correlations: Vec<Correlation> = by_ingredient
        .into_iter()
        .filter(|(_, (count, _))| *count >= MIN_MEALS)
        .map(|(name, (count, hits))| {
            let rate = hits as f64 / count as f64;
            let lift = if baseline > 0.0 { rate / baseline } else { 0.0 };
            Correlation {
                ingredient_name: name.to_owned(),
                meal_count: count,
                followed_by_abnormal: hits,
                rate_percent: percent(rate),
                baseline_rate_percent: percent(baseline),
                lift: (lift * 100.0).round() / 100.0,
            }
        })
        .collect();
    correlations.sort_by(|a, b| b.lift.total_cmp(&a.lift).then(b.meal_count.cmp(&a.meal_count)));

    Ok(Insights {
        meals_analysed: meals.len(),
        stool_entries_analysed: stools.len(),
        baseline_rate_percent: percent(baseline),
        minimum_meals_for_inclusion: MIN_MEALS,
        window_from_hours: WINDOW_FROM_HOURS,
        window_to_hours: WINDOW_TO_HOURS,
        correlations,
        bristol_distribution: SCALE
            .iter()
            .map(|kind| Bucket {
                bristol_type: kind.number,
                label: kind.label,
                count: stools
                    .iter()
                    .filter(|s| s.bristol_types.iter().any(|t| t.number == kind.number))
                    .count(),
            })
            .collect(),
    })
}

pub async fn insights(
    State(app): State<App>,
    user: User,
    Params(params): Params<RangeParams>,
) -> ApiResult<Json<Insights>> {
    let range = params.try_into()?;
    app.db.run(move |conn| analyse(conn, &user.id, range).map(Json)).await
}
