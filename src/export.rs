use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde::Deserialize;

use crate::App;
use crate::auth::User;
use crate::error::{ApiError, ApiResult, Params};
use crate::insights::{Entry, Event, Insights, analyse, events};
use crate::pdf::Document;
use crate::range::Range;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportParams {
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    time_zone: Option<String>,
}

/// What to export and how to show its times. They are rendered in the reader's own time
/// zone: that an entry happened at 23:40 means something clinically.
struct Job {
    range: Range,
    zone: TimeZone,
    zone_name: String,
}

impl Job {
    fn new(params: ExportParams) -> ApiResult<Self> {
        let zone_name = params
            .time_zone
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "UTC".to_owned());
        let zone = TimeZone::get(&zone_name)
            .map_err(|_| ApiError::bad_request(format!("Unknown time zone '{zone_name}'.")))?;
        Ok(Self { range: Range::new(params.from, params.to)?, zone, zone_name })
    }

    fn local(&self, time: Timestamp) -> DateTime {
        self.zone.to_datetime(time)
    }

    fn date(&self, time: Timestamp) -> String {
        self.local(time).strftime("%Y-%m-%d").to_string()
    }

    fn time(&self, time: Timestamp) -> String {
        self.local(time).strftime("%H:%M").to_string()
    }

    fn download(&self, extension: &str, content_type: &str, body: Vec<u8>) -> Response {
        let day = |time| self.local(time).strftime("%Y%m%d").to_string();
        let name =
            format!("food-diary-{}-{}.{extension}", day(self.range.from), day(self.range.to));
        let headers = [
            (header::CONTENT_TYPE, content_type.to_owned()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        ];
        (headers, body).into_response()
    }
}

/// One entry in words, shared by both formats.
struct Description {
    kind: &'static str,
    summary: String,
    detail: String,
    notes: String,
}

fn describe(event: &Event) -> Description {
    let (kind, summary, detail, notes) = match &event.entry {
        Entry::Meal(meal) => {
            let count = meal.ingredients.len();
            let plural = if count == 1 { "" } else { "s" };
            let names: Vec<String> = meal
                .ingredients
                .iter()
                .map(|item| match &item.quantity_note {
                    Some(note) => format!("{} ({note})", item.ingredient.name),
                    None => item.ingredient.name.clone(),
                })
                .collect();
            let summary = format!("{} — {count} ingredient{plural}", meal.meal_type.label());
            ("Meal", summary, names.join(", "), &meal.notes)
        }
        Entry::Stool(stool) => {
            let mut detail = Vec::new();
            if let Some(urgency) = stool.urgency {
                detail.push(format!("urgency {urgency}/5"));
            }
            if stool.had_blood {
                detail.push("blood present".to_owned());
            }
            let types = &stool.bristol_types;
            let numbers: Vec<String> = types.iter().map(|t| t.number.to_string()).collect();
            let labels: Vec<&str> = types.iter().map(|t| t.label).collect();
            let summary = format!("Bristol {} — {}", numbers.join(" + "), labels.join(" / "));
            ("Stool", summary, detail.join(", "), &stool.notes)
        }
        Entry::Symptom(symptom) => {
            let summary = format!("{} (severity {}/5)", symptom.label, symptom.severity);
            ("Symptom", summary, String::new(), &symptom.notes)
        }
    };
    Description { kind, summary, detail, notes: notes.clone().unwrap_or_default() }
}

pub async fn csv(
    State(app): State<App>,
    user: User,
    Params(params): Params<ExportParams>,
) -> ApiResult<Response> {
    let job = Job::new(params)?;
    let range = job.range;
    let events = app.db.run(move |conn| events(conn, &user.id, range)).await?;
    let body = render_csv(&job, &events).map_err(ApiError::internal)?;
    Ok(job.download("csv", "text/csv; charset=UTF-8", body))
}

fn render_csv(job: &Job, events: &[Event]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut writer =
        csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(Vec::new());
    writer.write_record(["Date", "Time", "Type", "Summary", "Detail", "Notes"])?;
    for event in events.iter().rev() {
        let entry = describe(event);
        writer.write_record([
            &job.date(event.occurred_at),
            &job.time(event.occurred_at),
            entry.kind,
            &entry.summary,
            &entry.detail,
            &entry.notes,
        ])?;
    }
    Ok(writer.into_inner()?)
}

pub async fn pdf(
    State(app): State<App>,
    user: User,
    Params(params): Params<ExportParams>,
) -> ApiResult<Response> {
    let job = Job::new(params)?;
    let range = job.range;
    let (events, insights) = app
        .db
        .run(move |conn| Ok((events(conn, &user.id, range)?, analyse(conn, &user.id, range)?)))
        .await?;
    let (job, body) = tokio::task::spawn_blocking(move || {
        let body = render_pdf(&job, &user.username, &events, &insights);
        (job, body)
    })
    .await
    .map_err(ApiError::internal)?;
    Ok(job.download("pdf", "application/pdf", body))
}

fn render_pdf(job: &Job, username: &str, events: &[Event], insights: &Insights) -> Vec<u8> {
    let mut doc = Document::new();
    doc.title("Food & digestion diary");
    doc.text(&format!(
        "Keeper: {username}    Period: {} to {}    Time zone: {}",
        job.date(job.range.from),
        job.date(job.range.to),
        job.zone_name
    ));

    doc.heading("Summary");
    doc.text(&format!(
        "{} meals and {} stool entries recorded. {}% of meals were followed by a stool entry \
         with a type outside Bristol 3-4 within {}-{} hours.",
        insights.meals_analysed,
        insights.stool_entries_analysed,
        insights.baseline_rate_percent,
        insights.window_from_hours,
        insights.window_to_hours
    ));

    if !insights.correlations.is_empty() {
        doc.heading("Ingredients most often preceding an abnormal entry");
        let rows = insights.correlations.iter().take(15).map(|c| {
            [
                c.ingredient_name.clone(),
                c.meal_count.to_string(),
                format!("{} ({}%)", c.followed_by_abnormal, c.rate_percent),
                format!("{:?}x", c.lift),
            ]
        });
        doc.table(["Ingredient", "Meals", "Followed by", "Lift"], [4.0, 1.4, 1.4, 1.2], rows);
        doc.small(
            "These are correlations across a small personal sample, not causes, and are not \
             medical advice.",
        );
    }

    doc.heading("Diary entries");
    if events.is_empty() {
        doc.text("No entries recorded in this period.");
    } else {
        let rows = events.iter().rev().map(|event| {
            let entry = describe(event);
            let parts: Vec<String> =
                [entry.detail, entry.notes].into_iter().filter(|p| !p.is_empty()).collect();
            [
                job.date(event.occurred_at),
                job.time(event.occurred_at),
                entry.kind.to_owned(),
                entry.summary,
                parts.join(" — "),
            ]
        });
        doc.table(["Date", "Time", "Type", "Summary", "Detail"], [1.3, 0.8, 1.1, 3.0, 2.4], rows);
    }
    doc.finish()
}
