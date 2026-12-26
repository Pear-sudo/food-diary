use std::collections::HashSet;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::auth::User;
use crate::db::{new_id, now, timestamp};
use crate::error::{ApiError, ApiResult, Body, Checks, Params};

const MAX_NAME_LENGTH: usize = 80;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ingredient {
    pub id: String,
    pub name: String,
    pub normalized_name: String,
}

impl Ingredient {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("display_name")?,
            normalized_name: row.get("normalized_name")?,
        })
    }
}

/// Trims, collapses inner whitespace and drops trailing punctuation, keeping the
/// user's own capitalisation.
fn clean_name(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.trim_end_matches(['.', ',', ';', ':', '!', '?']).trim_end().to_owned()
}

/// The single definition of "the same ingredient": " Olive  Oil. " and "olive oil"
/// both reduce to "olive oil".
pub fn normalize(raw: &str) -> String {
    clean_name(raw).to_lowercase()
}

pub fn check_name(checks: &mut Checks, name: &str, field: &str) {
    checks.require(!name.trim().is_empty(), field, "Ingredient name is required");
    checks.require(
        name.chars().count() <= MAX_NAME_LENGTH,
        field,
        "Ingredient name must be 80 characters or fewer",
    );
}

fn valid_normalized(raw: &str) -> ApiResult<String> {
    let normalized = normalize(raw);
    if normalized.is_empty() {
        return Err(ApiError::bad_request("Ingredient name cannot be blank."));
    }
    Ok(normalized)
}

fn find(conn: &Connection, user_id: &str, id: &str) -> ApiResult<Ingredient> {
    conn.query_row(
        "SELECT * FROM ingredients WHERE id = ?1 AND user_id = ?2",
        [id, user_id],
        Ingredient::from_row,
    )
    .optional()?
    .ok_or_else(|| ApiError::not_found("Ingredient not found."))
}

fn find_by_name(conn: &Connection, user_id: &str, name: &str) -> ApiResult<Option<Ingredient>> {
    Ok(conn
        .query_row(
            "SELECT * FROM ingredients WHERE user_id = ?1 AND normalized_name = ?2",
            [user_id, name],
            Ingredient::from_row,
        )
        .optional()?)
}

/// Returns the user's ingredient with this name, adding it if it is new. The spelling
/// first typed is kept.
pub fn get_or_create(conn: &Connection, user_id: &str, raw: &str) -> ApiResult<Ingredient> {
    let normalized = valid_normalized(raw)?;
    if let Some(existing) = find_by_name(conn, user_id, &normalized)? {
        return Ok(existing);
    }
    let created = Ingredient { id: new_id(), name: clean_name(raw), normalized_name: normalized };
    conn.execute(
        "INSERT INTO ingredients (id, user_id, display_name, normalized_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![created.id, user_id, created.name, created.normalized_name, now()],
    )?;
    Ok(created)
}

/// Three-character fragments of each word, padded so that beginnings weigh more. This
/// is the same definition PostgreSQL's pg_trgm uses.
fn trigrams(text: &str) -> HashSet<[char; 3]> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .flat_map(|word| {
            let padded: Vec<char> = "  ".chars().chain(word.chars()).chain([' ']).collect();
            padded.windows(3).map(|w| [w[0], w[1], w[2]]).collect::<Vec<_>>()
        })
        .collect()
}

fn similarity(a: &HashSet<[char; 3]>, b: &HashSet<[char; 3]>) -> f64 {
    let shared = a.intersection(b).count();
    let total = a.len() + b.len() - shared;
    if total == 0 { 0.0 } else { shared as f64 / total as f64 }
}

/// Exact match first, then prefix, then substring, then near misses, so that "tomatoe"
/// still finds "Tomato". One person's vocabulary is small enough to rank in memory.
fn rank(all: Vec<Ingredient>, query: &str) -> Vec<Ingredient> {
    let wanted = trigrams(query);
    let mut hits: Vec<(u8, f64, Ingredient)> = all
        .into_iter()
        .filter_map(|ingredient| {
            let name = &ingredient.normalized_name;
            let score = similarity(&trigrams(name), &wanted);
            let tier = if name == query {
                0
            } else if name.starts_with(query) {
                1
            } else if name.contains(query) {
                2
            } else if score > 0.3 {
                3
            } else {
                return None;
            };
            Some((tier, score, ingredient))
        })
        .collect();
    hits.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(b.1.total_cmp(&a.1))
            .then_with(|| a.2.normalized_name.cmp(&b.2.normalized_name))
    });
    hits.into_iter().map(|(_, _, ingredient)| ingredient).collect()
}

#[derive(Deserialize)]
pub struct Search {
    #[serde(default)]
    q: String,
    #[serde(default = "default_limit")]
    limit: i64,
}

fn default_limit() -> i64 {
    10
}

/// With no query, the user's most-used ingredients.
pub async fn autocomplete(
    State(app): State<App>,
    user: User,
    Params(search): Params<Search>,
) -> ApiResult<Json<Vec<Ingredient>>> {
    let all = app
        .db
        .run(move |conn| {
            let mut statement = conn.prepare(
                "SELECT i.* FROM ingredients i
                 LEFT JOIN meal_ingredients mi ON mi.ingredient_id = i.id
                 WHERE i.user_id = ?1 GROUP BY i.id
                 ORDER BY count(mi.meal_id) DESC, i.normalized_name",
            )?;
            let rows = statement.query_map([user.id], Ingredient::from_row)?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    let query = normalize(&search.q);
    let mut found = if query.is_empty() { all } else { rank(all, &query) };
    found.truncate(search.limit.clamp(1, 50) as usize);
    Ok(Json(found))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    #[serde(flatten)]
    ingredient: Ingredient,
    meal_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_used_at: Option<Timestamp>,
}

pub async fn list(State(app): State<App>, user: User) -> ApiResult<Json<Vec<Usage>>> {
    app.db
        .run(move |conn| {
            let mut statement = conn.prepare(
                "SELECT i.*, count(m.id) AS meal_count, max(m.eaten_at) AS last_used_at
                 FROM ingredients i
                 LEFT JOIN meal_ingredients mi ON mi.ingredient_id = i.id
                 LEFT JOIN meals m ON m.id = mi.meal_id
                 WHERE i.user_id = ?1 GROUP BY i.id ORDER BY i.normalized_name",
            )?;
            let rows = statement.query_map([user.id], |row| {
                let meal_count = row.get("meal_count")?;
                Ok(Usage {
                    ingredient: Ingredient::from_row(row)?,
                    meal_count,
                    last_used_at: if meal_count > 0 {
                        Some(timestamp(row, "last_used_at")?)
                    } else {
                        None
                    },
                })
            })?;
            Ok(Json(rows.collect::<Result<_, _>>()?))
        })
        .await
}

#[derive(Deserialize)]
pub struct NameRequest {
    name: Option<String>,
}

impl NameRequest {
    fn validated(self) -> ApiResult<String> {
        let name = self.name.unwrap_or_default();
        let mut checks = Checks::default();
        check_name(&mut checks, &name, "name");
        checks.finish()?;
        Ok(name)
    }
}

/// Idempotent: an existing ingredient is returned rather than duplicated.
pub async fn create(
    State(app): State<App>,
    user: User,
    Body(request): Body<NameRequest>,
) -> ApiResult<Json<Ingredient>> {
    let name = request.validated()?;
    app.db.run(move |conn| get_or_create(conn, &user.id, &name).map(Json)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Renamed {
    ingredient: Ingredient,
    /// The old name, when the rename merged two ingredients into one.
    #[serde(skip_serializing_if = "Option::is_none")]
    merged_from: Option<String>,
}

/// Renaming onto a name the user already has merges the two. Reconciling a typo is the
/// usual reason to rename, and refusing would leave them stuck with both.
pub async fn rename(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Body(request): Body<NameRequest>,
) -> ApiResult<Json<Renamed>> {
    let raw = request.validated()?;
    app.db
        .run(move |conn| {
            let old = find(conn, &user.id, &id)?;
            let normalized = valid_normalized(&raw)?;

            let target = find_by_name(conn, &user.id, &normalized)?.filter(|t| t.id != old.id);
            if let Some(target) = target {
                // A meal that lists both keeps its existing link to the target; the
                // leftover link goes when the old ingredient is deleted.
                conn.execute(
                    "UPDATE OR IGNORE meal_ingredients SET ingredient_id = ?2
                     WHERE ingredient_id = ?1",
                    [&old.id, &target.id],
                )?;
                conn.execute("DELETE FROM ingredients WHERE id = ?1", [&old.id])?;
                return Ok(Json(Renamed { ingredient: target, merged_from: Some(old.name) }));
            }

            let renamed =
                Ingredient { id: old.id, name: clean_name(&raw), normalized_name: normalized };
            conn.execute(
                "UPDATE ingredients SET display_name = ?2, normalized_name = ?3 WHERE id = ?1",
                [&renamed.id, &renamed.name, &renamed.normalized_name],
            )?;
            Ok(Json(Renamed { ingredient: renamed, merged_from: None }))
        })
        .await
}

#[derive(Deserialize)]
pub struct DeleteOptions {
    #[serde(default)]
    force: bool,
}

/// Deleting an ingredient that meals still use rewrites history, so it is refused
/// unless the caller confirms with `force=true`.
pub async fn delete(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Params(options): Params<DeleteOptions>,
) -> ApiResult<StatusCode> {
    app.db
        .run(move |conn| {
            let ingredient = find(conn, &user.id, &id)?;
            let uses: i64 = conn.query_row(
                "SELECT count(*) FROM meal_ingredients WHERE ingredient_id = ?1",
                [&ingredient.id],
                |row| row.get(0),
            )?;
            if uses > 0 && !options.force {
                let plural = if uses == 1 { "" } else { "s" };
                return Err(ApiError::conflict(format!(
                    "That ingredient is used by {uses} meal{plural}. Rename it onto another \
                     ingredient to merge them, or confirm to remove it from those meals."
                )));
            }
            conn.execute("DELETE FROM ingredients WHERE id = ?1", [&ingredient.id])?;
            Ok(StatusCode::NO_CONTENT)
        })
        .await
}

/// Resolves a meal's ingredients to rows, creating new ones. Duplicates within the list
/// collapse to one, keeping the first quantity note.
pub fn resolve(
    conn: &Connection,
    user_id: &str,
    names: Vec<(String, Option<String>)>,
) -> ApiResult<Vec<(Ingredient, Option<String>)>> {
    let mut seen = HashSet::new();
    let mut resolved = Vec::new();
    for (name, note) in names {
        let ingredient = get_or_create(conn, user_id, &name)?;
        if seen.insert(ingredient.id.clone()) {
            resolved.push((ingredient, note));
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisation_collapses_case_spacing_and_trailing_punctuation() {
        for raw in ["Olive Oil", " olive  oil ", "OLIVE OIL.", "Olive   Oil,", "olive oil"] {
            assert_eq!(normalize(raw), "olive oil");
        }
        assert_ne!(normalize("olive oil"), normalize("sunflower oil"));
    }

    #[test]
    fn similarity_matches_pg_trgm() {
        // SELECT similarity('word', 'two words') is documented as 0.363636.
        let score = similarity(&trigrams("word"), &trigrams("two words"));
        assert!((score - 0.363636).abs() < 0.0001, "{score}");
    }
}
