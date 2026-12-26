use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::auth::User;
use crate::db::{new_id, now, timestamp};
use crate::error::{ApiError, ApiResult, Body, Checks, Params, clean};
use crate::range::{Range, RangeParams};

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Band {
    Constipated,
    Normal,
    Loose,
}

#[derive(Serialize)]
pub struct BristolType {
    #[serde(rename = "type")]
    pub number: i64,
    pub label: &'static str,
    description: &'static str,
    pub band: Band,
}

const fn bristol(
    number: i64,
    label: &'static str,
    description: &'static str,
    band: Band,
) -> BristolType {
    BristolType { number, label, description, band }
}

/// The Bristol Stool Scale. Kept on the server so the form, the insights page and the
/// exported PDF all describe a type the same way.
pub static SCALE: [BristolType; 7] = [
    bristol(1, "Separate hard lumps", "Like nuts, hard to pass.", Band::Constipated),
    bristol(2, "Lumpy sausage", "Sausage-shaped but lumpy.", Band::Constipated),
    bristol(3, "Cracked sausage", "Sausage-shaped with cracks on the surface.", Band::Normal),
    bristol(4, "Smooth and soft", "Like a smooth, soft sausage or snake.", Band::Normal),
    bristol(5, "Soft blobs", "Soft blobs with clear-cut edges, passed easily.", Band::Loose),
    bristol(
        6,
        "Mushy, ragged edges",
        "Fluffy pieces with ragged edges, a mushy stool.",
        Band::Loose,
    ),
    bristol(7, "Entirely liquid", "Watery, no solid pieces.", Band::Loose),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoolEntry {
    pub id: String,
    pub occurred_at: Timestamp,
    /// One type, or two in ascending order when it was in between or mixed.
    pub bristol_types: Vec<&'static BristolType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub urgency: Option<i64>,
    pub had_blood: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip)]
    pub logged_at: Timestamp,
}

impl StoolEntry {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        let numbers: [Option<i64>; 2] = [row.get("bristol_type")?, row.get("bristol_type_2")?];
        let bristol_types = numbers
            .into_iter()
            .flatten()
            .map(|n| SCALE.iter().find(|t| t.number == n).ok_or(rusqlite::Error::InvalidQuery))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            id: row.get("id")?,
            occurred_at: timestamp(row, "occurred_at")?,
            bristol_types,
            urgency: row.get("urgency")?,
            had_blood: row.get("had_blood")?,
            notes: row.get("notes")?,
            logged_at: timestamp(row, "created_at")?,
        })
    }
}

impl StoolEntry {
    /// Whether any part of it was outside the normal types.
    pub fn is_abnormal(&self) -> bool {
        self.bristol_types.iter().any(|t| t.band != Band::Normal)
    }
}

/// Newest first.
pub fn in_range(conn: &Connection, user_id: &str, range: Range) -> ApiResult<Vec<StoolEntry>> {
    let (from, to) = range.micros();
    let mut statement = conn.prepare(
        "SELECT * FROM stool_entries
         WHERE user_id = ?1 AND occurred_at >= ?2 AND occurred_at < ?3
         ORDER BY occurred_at DESC, created_at DESC",
    )?;
    let rows = statement.query_map(params![user_id, from, to], StoolEntry::from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn not_found() -> ApiError {
    ApiError::not_found("Stool entry not found.")
}

fn find(conn: &Connection, user_id: &str, id: &str) -> ApiResult<StoolEntry> {
    conn.query_row(
        "SELECT * FROM stool_entries WHERE id = ?1 AND user_id = ?2",
        [id, user_id],
        StoolEntry::from_row,
    )
    .optional()?
    .ok_or_else(not_found)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoolRequest {
    occurred_at: Timestamp,
    bristol_types: Vec<i64>,
    urgency: Option<i64>,
    #[serde(default)]
    had_blood: bool,
    notes: Option<String>,
}

impl StoolRequest {
    /// The types as stored: lowest first, with a repeated type counted once. None unless
    /// that leaves one or two.
    fn stored_types(&self) -> Option<(i64, Option<i64>)> {
        let mut types = self.bristol_types.clone();
        types.sort_unstable();
        types.dedup();
        match types[..] {
            [only] => Some((only, None)),
            [first, second] => Some((first, Some(second))),
            _ => None,
        }
    }

    /// Returns the types to store.
    fn validate(&self) -> ApiResult<(i64, Option<i64>)> {
        let mut checks = Checks::default();
        checks.not_in_future(self.occurred_at, "occurredAt");
        checks.require(
            self.bristol_types.iter().all(|t| (1..=7).contains(t)),
            "bristolTypes",
            "Bristol type must be between 1 and 7",
        );
        checks.require(
            self.urgency.is_none_or(|u| (1..=5).contains(&u)),
            "urgency",
            "Urgency must be between 1 and 5",
        );
        checks.notes(self.notes.as_deref());
        checks.finish()?;
        self.stored_types()
            .ok_or_else(|| ApiError::field("bristolTypes", "Choose one or two types"))
    }
}

pub async fn scale(_: User) -> Json<&'static [BristolType]> {
    Json(&SCALE)
}

pub async fn list(
    State(app): State<App>,
    user: User,
    Params(params): Params<RangeParams>,
) -> ApiResult<Json<Vec<StoolEntry>>> {
    let range = params.try_into()?;
    app.db.run(move |conn| in_range(conn, &user.id, range).map(Json)).await
}

pub async fn get(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
) -> ApiResult<Json<StoolEntry>> {
    app.db.run(move |conn| find(conn, &user.id, &id).map(Json)).await
}

pub async fn create(
    State(app): State<App>,
    user: User,
    Body(request): Body<StoolRequest>,
) -> ApiResult<(StatusCode, Json<StoolEntry>)> {
    let (first, second) = request.validate()?;
    app.db
        .run(move |conn| {
            let id = new_id();
            conn.execute(
                "INSERT INTO stool_entries
                 (id, user_id, occurred_at, bristol_type, bristol_type_2, urgency, had_blood,
                  notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    user.id,
                    request.occurred_at.as_microsecond(),
                    first,
                    second,
                    request.urgency,
                    request.had_blood,
                    clean(request.notes),
                    now()
                ],
            )?;
            Ok((StatusCode::CREATED, Json(find(conn, &user.id, &id)?)))
        })
        .await
}

pub async fn update(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Body(request): Body<StoolRequest>,
) -> ApiResult<Json<StoolEntry>> {
    let (first, second) = request.validate()?;
    app.db
        .run(move |conn| {
            conn.execute(
                "UPDATE stool_entries SET occurred_at = ?3, bristol_type = ?4,
                 bristol_type_2 = ?5, urgency = ?6, had_blood = ?7, notes = ?8 WHERE id = ?1 AND user_id = ?2",
                params![
                    id,
                    user.id,
                    request.occurred_at.as_microsecond(),
                    first,
                    second,
                    request.urgency,
                    request.had_blood,
                    clean(request.notes)
                ],
            )?;
            find(conn, &user.id, &id).map(Json)
        })
        .await
}

pub async fn delete(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    app.db
        .run(move |conn| {
            let sql = "DELETE FROM stool_entries WHERE id = ?1 AND user_id = ?2";
            match conn.execute(sql, [id, user.id])? {
                0 => Err(not_found()),
                _ => Ok(StatusCode::NO_CONTENT),
            }
        })
        .await
}
