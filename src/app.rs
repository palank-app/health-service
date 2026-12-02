//! The public page and the JSON behind it. Both read the same summary, so
//! what a machine polls and what a person sees cannot disagree.

use topcoat::context::Cx;
use topcoat::router::response::{IntoResponse, Response};
use topcoat::router::{page, route, Body};
use topcoat::view::{component, view};
use topcoat::Result;

use crate::db::{self, Check};

/// How many probes the strip shows. At one probe every five minutes, this
/// is a little over eight hours.
const STRIP: i64 = 100;

/// A target with its history folded into what the page shows.
struct Row {
    name: String,
    slug: String,
    /// Newest first, as stored.
    checks: Vec<Check>,
}

impl Row {
    fn up(&self) -> Option<bool> {
        self.checks.first().map(|c| c.ok == 1)
    }

    /// Share of probes that answered as expected, over the strip.
    fn uptime(&self) -> Option<f64> {
        if self.checks.is_empty() {
            return None;
        }
        let ok = self.checks.iter().filter(|c| c.ok == 1).count() as f64;
        Some(ok * 100.0 / self.checks.len() as f64)
    }

    fn latency(&self) -> Option<i64> {
        self.checks.first().map(|c| c.latency_ms)
    }

    /// The build the target reported on the last probe.
    fn commit(&self) -> Option<&str> {
        self.checks.first()?.sha.as_deref()
    }

    /// Seconds since the target's process started, on the last probe.
    fn age(&self) -> Option<i64> {
        self.checks.first()?.age
    }
}

/// An age a reader takes in at a glance. The largest unit alone is enough
/// to tell a long-running service from one that just restarted.
fn since(seconds: i64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;

    if days > 0 {
        format!("{days} j")
    } else if hours > 0 {
        format!("{hours} h")
    } else {
        format!("{minutes} min")
    }
}

async fn summary() -> Result<Vec<Row>> {
    let mut rows = Vec::new();
    for target in db::targets().await? {
        rows.push(Row {
            name: target.name,
            checks: db::history_of(&target.slug, STRIP).await?,
            slug: target.slug,
        });
    }
    Ok(rows)
}

/// A probe time as a reader on Paris time reads it.
fn clock(at: &str) -> String {
    match at.parse::<chrono::DateTime<chrono::Utc>>() {
        Ok(t) => t.with_timezone(&chrono_tz::Europe::Paris).format("%H:%M").to_string(),
        Err(_) => at.to_string(),
    }
}

#[component]
async fn strip(checks: Vec<Check>) -> Result {
    // Oldest on the left, as a timeline reads. A target with fewer than
    // STRIP checks -- newly watched -- pads the front with empty slots, so
    // every strip is the same width and the newest probe sits at the same
    // right edge as a full one.
    let bars: Vec<&Check> = checks.iter().rev().collect();
    let padding = STRIP as usize - bars.len();
    view! {
        <div class="strip">
            for _ in 0..padding {
                <span class="bar pad"></span>
            }
            for check in bars {
                <span class=(if check.ok == 1 { "bar up" } else { "bar down" })>
                    <span class="tip">(clock(&check.at))</span>
                </span>
            }
        </div>
    }
}

#[page("/")]
async fn status(_cx: &Cx) -> Result {
    let rows = summary().await?;
    let title = db::settings().await?.site_name().to_string();
    let all_up = rows.iter().all(|r| r.up() == Some(true));
    let any_known = rows.iter().any(|r| r.up().is_some());

    view! {
        <!DOCTYPE html>
        <html lang="fr">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>(&title)</title>
                <meta name="description" content="L'état des services, sondés toutes les cinq minutes.">
                <link rel="stylesheet" href="/_static/site.css">
                <link rel="icon" href="https://r2.palank.fr/public/brand/favicon.svg">
            </head>
            <body>
                <main>
                    <h1>(&title)</h1>
                    <p class=(if all_up && any_known { "banner up" } else if any_known { "banner down" } else { "banner unknown" })>
                        if !any_known {
                            "Aucune sonde pour l'instant."
                        } else if all_up {
                            "Tous les services répondent."
                        } else {
                            "Un service ne répond pas comme attendu."
                        }
                    </p>

                    <ul class="services">
                        for row in rows {
                            <li class="service">
                                <div class="head">
                                    <span class=(match row.up() {
                                        Some(true) => "dot up",
                                        Some(false) => "dot down",
                                        None => "dot unknown",
                                    })></span>
                                    <span class="name">(&row.name)</span>
                                    <span class="build">
                                        if let Some(commit) = row.commit() {
                                            <span class="commit">(commit)</span>
                                        }
                                        if let Some(age) = row.age() {
                                            <span class="age">(since(age))</span>
                                        }
                                    </span>
                                    <span class="numbers">
                                        if let Some(uptime) = row.uptime() {
                                            (format!("{uptime:.1} %"))
                                        }
                                    </span>
                                </div>
                                strip(checks: row.checks)
                            </li>
                        }
                    </ul>
                </main>
                <script src="/_static/matrix-hover.js"></script>
            </body>
        </html>
    }
}

struct Json(String);

impl IntoResponse for Json {
    fn into_response(self, _cx: &Cx) -> Result<Response> {
        Ok(Response::builder()
            .header("Content-Type", "application/json; charset=utf-8")
            .header("Cache-Control", "public, max-age=30")
            .body(Body::from(self.0))?)
    }
}

#[derive(serde::Serialize)]
struct Reported {
    slug: String,
    name: String,
    up: Option<bool>,
    uptime: Option<f64>,
    latency_ms: Option<i64>,
    commit: Option<String>,
    /// Seconds since the service started. Not `uptime`: that field is the
    /// share of probes that passed.
    age_s: Option<i64>,
}

/// The same summary, for whatever polls it.
#[route(GET "/api/status")]
async fn api(_cx: &Cx) -> Result<Json> {
    let services: Vec<Reported> = summary()
        .await?
        .into_iter()
        .map(|row| Reported {
            up: row.up(),
            uptime: row.uptime().map(|u| (u * 10.0).round() / 10.0),
            latency_ms: row.latency(),
            commit: row.commit().map(str::to_owned),
            age_s: row.age(),
            slug: row.slug,
            name: row.name,
        })
        .collect();
    Ok(Json(serde_json::json!({ "services": services }).to_string()))
}
