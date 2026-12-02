//! The health payload every Palank service answers with, so the probe of
//! this page reads its own Worker like any other target.

use std::cell::{Cell, RefCell};

use topcoat::context::Cx;
use topcoat::router::response::{IntoResponse, Response};
use topcoat::router::{route, Body};
use topcoat::Result;

use crate::db;

thread_local! {
    static COMMIT: RefCell<String> = RefCell::new(String::from("dev"));
    // A Worker has no clock outside a request, so the start is the first health call of the isolate.
    static STARTED_AT: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Reads the build of this Worker. Workers Builds passes the full sha as `GIT_SHA`.
pub fn install(env: &worker::Env) {
    if let Ok(sha) = env.var("GIT_SHA") {
        let sha = sha.to_string();
        if !sha.is_empty() {
            COMMIT.with(|cell| *cell.borrow_mut() = sha.chars().take(6).collect());
        }
    }
}

fn now_s() -> u64 {
    worker::Date::now().as_millis() / 1000
}

/// The service and the two D1 databases it owns. A database that does not
/// answer gives `degraded` with 503, so a probe that reads only the status
/// code still sees it.
#[route(GET "/api/v1/health")]
async fn health(_cx: &Cx) -> Result<Health> {
    let started_at = STARTED_AT.with(|cell| {
        let at = cell.get().unwrap_or_else(now_s);
        cell.set(Some(at));
        at
    });
    let database = db::ping().await;
    let timestamp = now_s();

    let (status, database_status) = match database {
        Ok(()) => ("ok", "ok"),
        Err(e) => {
            // The endpoint is public. The reason goes to the log only.
            worker::console_error!("health: database: {e}");
            ("degraded", "error")
        }
    };

    Ok(Health {
        code: if status == "ok" { 200 } else { 503 },
        body: serde_json::json!({
            "status": status,
            "service": env!("CARGO_PKG_NAME"),
            "version": env!("CARGO_PKG_VERSION"),
            "commit": COMMIT.with(|cell| cell.borrow().clone()),
            "timestamp": timestamp,
            "uptime": timestamp.saturating_sub(started_at),
            "database": { "status": database_status },
        })
        .to_string(),
    })
}

struct Health {
    code: u16,
    body: String,
}

impl IntoResponse for Health {
    fn into_response(self, _cx: &Cx) -> Result<Response> {
        Ok(Response::builder()
            .status(self.code)
            .header("Content-Type", "application/json; charset=utf-8")
            .header("Cache-Control", "no-store")
            .body(Body::from(self.body))?)
    }
}
