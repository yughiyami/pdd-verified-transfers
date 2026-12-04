//! Untrusted HTTP glue. Authorization and money rules are NOT decided here:
//! they are decided by `verified::handler::handle_transfer`.

use crate::trusted::auth;
use crate::trusted::clock::Clock;
use crate::trusted::http_map::{self, ApiError, LoginRequest};
use crate::trusted::store::{load_bank, SqliteEnv};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower_http::services::ServeDir;
use verified::handler::{handle_transfer, Env, HandlerError};

#[derive(Clone)]
pub struct AppConfig {
    pub frontend_dir: PathBuf,
    pub receipt_path: PathBuf,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub clock: Arc<dyn Clock>,
    pub config: AppConfig,
}

pub fn app(state: AppState) -> Router {
    let static_files = ServeDir::new(state.config.frontend_dir.clone()).append_index_html_on_directories(true);
    Router::new()
        .route("/api/health", get(health))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/accounts", get(my_accounts))
        .route("/api/accounts/{id}/holder", get(holder))
        .route("/api/transfers", post(create_transfer).get(list_transfers))
        .route("/api/verification", get(verification))
        .fallback_service(static_files)
        .with_state(state)
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    v.strip_prefix("Bearer ").map(|t| t.trim().to_string())
}

fn err(status: StatusCode, code: &'static str, message: &'static str) -> Response {
    (status, Json(json!({ "error": ApiError { code, message } }))).into_response()
}

fn handler_err(e: &HandlerError) -> Response {
    err(http_map::error_status(e), http_map::error_code(e), http_map::error_message(e))
}

fn unauthenticated() -> Response {
    handler_err(&HandlerError::Unauthenticated)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn login(State(st): State<AppState>, body: Bytes) -> Response {
    let Ok(req) = serde_json::from_slice::<LoginRequest>(&body) else {
        return err(StatusCode::BAD_REQUEST, "bad_request", "Malformed request body");
    };
    let conn = st.db.lock().unwrap();
    let Some(user) = auth::verify_credentials(&conn, &req.username, &req.password) else {
        return err(StatusCode::UNAUTHORIZED, "invalid_credentials", "Invalid username or password");
    };
    match auth::create_session(&conn, user.id, st.clock.now_millis()) {
        Ok(token) => Json(json!({
            "token": token,
            "user": { "id": user.id, "username": user.username, "display_name": user.display_name }
        }))
        .into_response(),
        Err(_) => handler_err(&HandlerError::Storage),
    }
}

async fn logout(State(st): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(t) = bearer(&headers) {
        auth::delete_session(&st.db.lock().unwrap(), &t);
    }
    StatusCode::NO_CONTENT.into_response()
}

/// Resolves the bearer token to a user id using the trusted session check.
fn session_user(conn: &mut Connection, clock: &dyn Clock, headers: &HeaderMap) -> Option<u64> {
    let token = bearer(headers)?;
    let env = SqliteEnv::new(conn, clock);
    env.authenticate(&token)
}

async fn my_accounts(State(st): State<AppState>, headers: HeaderMap) -> Response {
    let mut conn = st.db.lock().unwrap();
    let Some(uid) = session_user(&mut conn, st.clock.as_ref(), &headers) else {
        return unauthenticated();
    };
    let _ = SqliteEnv::new(&mut conn, st.clock.as_ref()).rollover_daily_counters();
    let Ok(bank) = load_bank(&conn) else { return handler_err(&HandlerError::Storage) };
    let labels: std::collections::HashMap<u64, String> = conn
        .prepare("SELECT id, label FROM accounts")
        .and_then(|mut s| s.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?)))?.collect())
        .unwrap_or_default();
    let accounts: Vec<_> = bank
        .accounts
        .iter()
        .filter(|a| a.owner == uid)
        .map(|a| {
            json!({
                "id": a.id,
                "label": labels.get(&a.id).cloned().unwrap_or_default(),
                "balance_cents": a.balance,
                "active": a.active,
                "daily_sent_cents": a.daily_sent,
                "daily_remaining_cents": bank.daily_limit.saturating_sub(a.daily_sent),
            })
        })
        .collect();
    Json(json!({ "daily_limit_cents": bank.daily_limit, "accounts": accounts })).into_response()
}

/// Payee confirmation: who holds this account (no balances, no status).
async fn holder(State(st): State<AppState>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let mut conn = st.db.lock().unwrap();
    if session_user(&mut conn, st.clock.as_ref(), &headers).is_none() {
        return unauthenticated();
    }
    let row = conn.query_row(
        "SELECT a.label, u.display_name FROM accounts a JOIN users u ON u.id = a.owner_id WHERE a.id = ?1",
        params![id as i64],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    );
    match row {
        Ok((label, holder)) => Json(json!({ "id": id, "label": label, "holder": holder })).into_response(),
        Err(_) => handler_err(&HandlerError::Rejected(verified::model::TransferError::AccountNotFound)),
    }
}

async fn create_transfer(State(st): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let token = bearer(&headers).unwrap_or_default();
    let Some(req) = http_map::parse_transfer(&body) else {
        // Unauthenticated callers learn nothing about body validation.
        let mut conn = st.db.lock().unwrap();
        if session_user(&mut conn, st.clock.as_ref(), &headers).is_none() {
            return unauthenticated();
        }
        return err(StatusCode::BAD_REQUEST, "bad_request", "Malformed request body");
    };
    let mut conn = st.db.lock().unwrap();
    let mut env = SqliteEnv::new(&mut conn, st.clock.as_ref());
    let _ = env.rollover_daily_counters();
    match handle_transfer(&mut env, &token, req.from_account, req.to_account, req.amount_cents) {
        Ok(entry) => (
            StatusCode::CREATED,
            Json(json!({
                "entry": {
                    "entry_id": entry.entry_id,
                    "from_account": entry.from_id,
                    "to_account": entry.to_id,
                    "amount_cents": entry.amount,
                    "timestamp": entry.timestamp,
                }
            })),
        )
            .into_response(),
        Err(e) => handler_err(&e),
    }
}

async fn list_transfers(State(st): State<AppState>, headers: HeaderMap) -> Response {
    let mut conn = st.db.lock().unwrap();
    let Some(uid) = session_user(&mut conn, st.clock.as_ref(), &headers) else {
        return unauthenticated();
    };
    let sql = "
        SELECT l.entry_id, l.from_id, l.to_id, l.amount, l.timestamp,
               fa.label, fu.display_name, ta.label, tu.display_name,
               (fa.owner_id = ?1) AS outgoing
        FROM ledger l
        JOIN accounts fa ON fa.id = l.from_id JOIN users fu ON fu.id = fa.owner_id
        JOIN accounts ta ON ta.id = l.to_id   JOIN users tu ON tu.id = ta.owner_id
        WHERE fa.owner_id = ?1 OR ta.owner_id = ?1
        ORDER BY l.seq DESC";
    let result: rusqlite::Result<Vec<serde_json::Value>> = conn.prepare(sql).and_then(|mut s| {
        s.query_map(params![uid as i64], |r| {
            Ok(json!({
                "entry_id": r.get::<_, i64>(0)?,
                "from_account": r.get::<_, i64>(1)?,
                "to_account": r.get::<_, i64>(2)?,
                "amount_cents": r.get::<_, i64>(3)?,
                "timestamp": r.get::<_, i64>(4)?,
                "from_label": r.get::<_, String>(5)?,
                "from_holder": r.get::<_, String>(6)?,
                "to_label": r.get::<_, String>(7)?,
                "to_holder": r.get::<_, String>(8)?,
                "direction": if r.get::<_, i64>(9)? != 0 { "out" } else { "in" },
            }))
        })?
        .collect()
    });
    match result {
        Ok(entries) => Json(json!({ "entries": entries })).into_response(),
        Err(_) => handler_err(&HandlerError::Storage),
    }
}

/// The PDD receipt generated by `scripts/run-all.sh` (public, read-only).
async fn verification(State(st): State<AppState>) -> Response {
    match std::fs::read(&st.config.receipt_path) {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
        Err(_) => err(
            StatusCode::SERVICE_UNAVAILABLE,
            "receipt_missing",
            "Receipt not generated yet; run scripts/run-all.sh",
        ),
    }
}
