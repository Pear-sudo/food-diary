use std::collections::HashMap;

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
use crate::ingredients::{self, Ingredient};
use crate::range::{Range, RangeParams};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MealType {
    Breakfast,
    Lunch,
    Dinner,
    Snack,
    Drink,
}

impl MealType {
    const ALL: [Self; 5] = [Self::Breakfast, Self::Lunch, Self::Dinner, Self::Snack, Self::Drink];

    pub fn label(self) -> &'static str {
        match self {
            Self::Breakfast => "Breakfast",
            Self::Lunch => "Lunch",
            Self::Dinner => "Dinner",
            Self::Snack => "Snack",
            Self::Drink => "Drink",
        }
    }

    fn stored(self) -> String {
        self.label().to_uppercase()
    }

    fn from_stored(text: &str) -> rusqlite::Result<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.stored() == text)
            .ok_or(rusqlite::Error::InvalidQuery)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MealIngredient {
    pub ingredient: Ingredient,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity_note: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meal {
    pub id: String,
    pub meal_type: MealType,
    pub eaten_at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub ingredients: Vec<MealIngredient>,
    #[serde(skip)]
    pub logged_at: Timestamp,
}

impl Meal {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            meal_type: MealType::from_stored(row.get_ref("meal_type")?.as_str()?)?,
            eaten_at: timestamp(row, "eaten_at")?,
            notes: row.get("notes")?,
            ingredients: Vec::new(),
            logged_at: timestamp(row, "created_at")?,
        })
    }
}

fn meal_ingredient(row: &Row) -> rusqlite::Result<MealIngredient> {
    Ok(MealIngredient {
        ingredient: Ingredient::from_row(row)?,
        quantity_note: row.get("quantity_note")?,
    })
}

fn sort(ingredients: &mut [MealIngredient]) {
    ingredients.sort_by_cached_key(|item| item.ingredient.name.to_lowercase());
}

/// Newest first.
pub fn in_range(conn: &Connection, user_id: &str, range: Range) -> ApiResult<Vec<Meal>> {
    let (from, to) = range.micros();
    let mut links: HashMap<String, Vec<MealIngredient>> = HashMap::new();
    let mut statement = conn.prepare(
        "SELECT mi.meal_id, mi.quantity_note, i.* FROM meals m
         JOIN meal_ingredients mi ON mi.meal_id = m.id
         JOIN ingredients i ON i.id = mi.ingredient_id
         WHERE m.user_id = ?1 AND m.eaten_at >= ?2 AND m.eaten_at < ?3",
    )?;
    let mut rows = statement.query(params![user_id, from, to])?;
    while let Some(row) = rows.next()? {
        links.entry(row.get("meal_id")?).or_default().push(meal_ingredient(row)?);
    }

    let mut statement = conn.prepare(
        "SELECT * FROM meals WHERE user_id = ?1 AND eaten_at >= ?2 AND eaten_at < ?3
         ORDER BY eaten_at DESC, created_at DESC",
    )?;
    let meals = statement.query_map(params![user_id, from, to], Meal::from_row)?;
    meals
        .map(|meal| {
            let mut meal = meal?;
            meal.ingredients = links.remove(&meal.id).unwrap_or_default();
            sort(&mut meal.ingredients);
            Ok(meal)
        })
        .collect()
}

fn not_found() -> ApiError {
    ApiError::not_found("Meal not found.")
}

/// Always looked up together with the owner, so one account cannot reach another's.
fn find(conn: &Connection, user_id: &str, id: &str) -> ApiResult<Meal> {
    let mut meal = conn
        .query_row(
            "SELECT * FROM meals WHERE id = ?1 AND user_id = ?2",
            [id, user_id],
            Meal::from_row,
        )
        .optional()?
        .ok_or_else(not_found)?;
    let mut statement = conn.prepare(
        "SELECT mi.quantity_note, i.* FROM meal_ingredients mi
         JOIN ingredients i ON i.id = mi.ingredient_id WHERE mi.meal_id = ?1",
    )?;
    meal.ingredients =
        statement.query_map([id], meal_ingredient)?.collect::<Result<Vec<_>, _>>()?;
    sort(&mut meal.ingredients);
    Ok(meal)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IngredientInput {
    name: String,
    quantity_note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealRequest {
    meal_type: MealType,
    eaten_at: Timestamp,
    notes: Option<String>,
    #[serde(default)]
    ingredients: Vec<IngredientInput>,
}

impl MealRequest {
    fn validate(&self) -> ApiResult<()> {
        let mut checks = Checks::default();
        checks.not_in_future(self.eaten_at, "eatenAt");
        checks.notes(self.notes.as_deref());
        checks.require(
            (1..=50).contains(&self.ingredients.len()),
            "ingredients",
            "A meal needs between 1 and 50 ingredients",
        );
        for (index, item) in self.ingredients.iter().enumerate() {
            let field = format!("ingredients[{index}].name");
            ingredients::check_name(&mut checks, &item.name, &field);
            checks.require(
                item.quantity_note.as_ref().is_none_or(|note| note.chars().count() <= 60),
                format!("ingredients[{index}].quantityNote"),
                "Quantity note must be 60 characters or fewer",
            );
        }
        checks.finish()
    }
}

/// Replaces the meal's ingredient links with the submitted ones.
fn link(
    conn: &Connection,
    user_id: &str,
    meal_id: &str,
    items: Vec<IngredientInput>,
) -> ApiResult<()> {
    let names = items.into_iter().map(|i| (i.name, clean(i.quantity_note))).collect();
    let resolved = ingredients::resolve(conn, user_id, names)?;
    conn.execute("DELETE FROM meal_ingredients WHERE meal_id = ?1", [meal_id])?;
    for (ingredient, note) in resolved {
        conn.execute(
            "INSERT INTO meal_ingredients (meal_id, ingredient_id, quantity_note)
             VALUES (?1, ?2, ?3)",
            params![meal_id, ingredient.id, note],
        )?;
    }
    Ok(())
}

pub async fn list(
    State(app): State<App>,
    user: User,
    Params(params): Params<RangeParams>,
) -> ApiResult<Json<Vec<Meal>>> {
    let range = params.try_into()?;
    app.db.run(move |conn| in_range(conn, &user.id, range).map(Json)).await
}

pub async fn get(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
) -> ApiResult<Json<Meal>> {
    app.db.run(move |conn| find(conn, &user.id, &id).map(Json)).await
}

pub async fn create(
    State(app): State<App>,
    user: User,
    Body(request): Body<MealRequest>,
) -> ApiResult<(StatusCode, Json<Meal>)> {
    request.validate()?;
    app.db
        .run(move |conn| {
            let id = new_id();
            conn.execute(
                "INSERT INTO meals (id, user_id, meal_type, eaten_at, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    user.id,
                    request.meal_type.stored(),
                    request.eaten_at.as_microsecond(),
                    clean(request.notes),
                    now()
                ],
            )?;
            link(conn, &user.id, &id, request.ingredients)?;
            Ok((StatusCode::CREATED, Json(find(conn, &user.id, &id)?)))
        })
        .await
}

pub async fn update(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Body(request): Body<MealRequest>,
) -> ApiResult<Json<Meal>> {
    request.validate()?;
    app.db
        .run(move |conn| {
            let changed = conn.execute(
                "UPDATE meals SET meal_type = ?3, eaten_at = ?4, notes = ?5
                 WHERE id = ?1 AND user_id = ?2",
                params![
                    id,
                    user.id,
                    request.meal_type.stored(),
                    request.eaten_at.as_microsecond(),
                    clean(request.notes)
                ],
            )?;
            if changed == 0 {
                return Err(not_found());
            }
            link(conn, &user.id, &id, request.ingredients)?;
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
            let sql = "DELETE FROM meals WHERE id = ?1 AND user_id = ?2";
            match conn.execute(sql, [id, user.id])? {
                0 => Err(not_found()),
                _ => Ok(StatusCode::NO_CONTENT),
            }
        })
        .await
}
