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

#[derive(Clone, Copy, Serialize)]
pub struct SymptomType {
    pub value: &'static str,
    pub label: &'static str,
}

const fn symptom(value: &'static str, label: &'static str) -> SymptomType {
    SymptomType { value, label }
}

static TYPES: [SymptomType; 9] = [
    symptom("BLOATING", "Bloating"),
    symptom("ABDOMINAL_PAIN", "Abdominal pain"),
    symptom("CRAMPING", "Cramping"),
    symptom("NAUSEA", "Nausea"),
    symptom("HEARTBURN", "Heartburn"),
    symptom("GAS", "Gas"),
    symptom("FATIGUE", "Fatigue"),
    symptom("URGENCY", "Urgency"),
    symptom("OTHER", "Other"),
];

fn lookup(value: &str) -> Option<SymptomType> {
    TYPES.iter().copied().find(|t| t.value == value)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymptomEntry {
    pub id: String,
    pub occurred_at: Timestamp,
    pub symptom_type: &'static str,
    pub label: &'static str,
    pub severity: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip)]
    pub logged_at: Timestamp,
}

impl SymptomEntry {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        let kind =
            lookup(row.get_ref("symptom_type")?.as_str()?).ok_or(rusqlite::Error::InvalidQuery)?;
        Ok(Self {
            id: row.get("id")?,
            occurred_at: timestamp(row, "occurred_at")?,
            symptom_type: kind.value,
            label: kind.label,
            severity: row.get("severity")?,
            notes: row.get("notes")?,
            logged_at: timestamp(row, "created_at")?,
        })
    }
}

/// Newest first.
pub fn in_range(conn: &Connection, user_id: &str, range: Range) -> ApiResult<Vec<SymptomEntry>> {
    let (from, to) = range.micros();
    let mut statement = conn.prepare(
        "SELECT * FROM symptom_entries
         WHERE user_id = ?1 AND occurred_at >= ?2 AND occurred_at < ?3
         ORDER BY occurred_at DESC, created_at DESC",
    )?;
    let rows = statement.query_map(params![user_id, from, to], SymptomEntry::from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn not_found() -> ApiError {
    ApiError::not_found("Symptom entry not found.")
}

fn find(conn: &Connection, user_id: &str, id: &str) -> ApiResult<SymptomEntry> {
    conn.query_row(
        "SELECT * FROM symptom_entries WHERE id = ?1 AND user_id = ?2",
        [id, user_id],
        SymptomEntry::from_row,
    )
    .optional()?
    .ok_or_else(not_found)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymptomRequest {
    occurred_at: Timestamp,
    symptom_type: String,
    severity: i64,
    notes: Option<String>,
}

impl SymptomRequest {
    fn validate(&self) -> ApiResult<()> {
        let mut checks = Checks::default();
        checks.not_in_future(self.occurred_at, "occurredAt");
        checks.require(
            lookup(&self.symptom_type).is_some(),
            "symptomType",
            "That is not a known symptom",
        );
        checks.require(
            (1..=5).contains(&self.severity),
            "severity",
            "Severity must be between 1 and 5",
        );
        checks.notes(self.notes.as_deref());
        checks.finish()
    }
}

pub async fn types(_: User) -> Json<&'static [SymptomType]> {
    Json(&TYPES)
}

pub async fn list(
    State(app): State<App>,
    user: User,
    Params(params): Params<RangeParams>,
) -> ApiResult<Json<Vec<SymptomEntry>>> {
    let range = params.try_into()?;
    app.db.run(move |conn| in_range(conn, &user.id, range).map(Json)).await
}

pub async fn get(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
) -> ApiResult<Json<SymptomEntry>> {
    app.db.run(move |conn| find(conn, &user.id, &id).map(Json)).await
}

pub async fn create(
    State(app): State<App>,
    user: User,
    Body(request): Body<SymptomRequest>,
) -> ApiResult<(StatusCode, Json<SymptomEntry>)> {
    request.validate()?;
    app.db
        .run(move |conn| {
            let id = new_id();
            conn.execute(
                "INSERT INTO symptom_entries
                 (id, user_id, occurred_at, symptom_type, severity, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    user.id,
                    request.occurred_at.as_microsecond(),
                    request.symptom_type,
                    request.severity,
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
    Body(request): Body<SymptomRequest>,
) -> ApiResult<Json<SymptomEntry>> {
    request.validate()?;
    app.db
        .run(move |conn| {
            conn.execute(
                "UPDATE symptom_entries
                 SET occurred_at = ?3, symptom_type = ?4, severity = ?5, notes = ?6
                 WHERE id = ?1 AND user_id = ?2",
                params![
                    id,
                    user.id,
                    request.occurred_at.as_microsecond(),
                    request.symptom_type,
                    request.severity,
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
            let sql = "DELETE FROM symptom_entries WHERE id = ?1 AND user_id = ?2";
            match conn.execute(sql, [id, user.id])? {
                0 => Err(not_found()),
                _ => Ok(StatusCode::NO_CONTENT),
            }
        })
        .await
}
