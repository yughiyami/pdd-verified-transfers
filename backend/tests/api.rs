//! Integration tests: the real router + in-memory SQLite + seeded demo data.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use backend::trusted::clock::{FixedClock, MILLIS_PER_DAY};
use backend::trusted::store::load_bank;
use backend::{app, seed, AppConfig, AppState};
use http_body_util::BodyExt;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const T0: u64 = 20_000 * MILLIS_PER_DAY + 3_600_000;

struct Harness {
    app: Router,
    state: AppState,
    clock: Arc<FixedClock>,
}

fn harness() -> Harness {
    let mut conn = Connection::open_in_memory().unwrap();
    seed::seed_if_empty(&mut conn).unwrap();
    let clock = Arc::new(FixedClock::new(T0));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        clock: clock.clone(),
        config: AppConfig {
            frontend_dir: root.join("frontend"),
            receipt_path: std::env::temp_dir().join("pdd-test-missing-receipt.json"),
        },
    };
    Harness { app: app(state.clone()), state, clock }
}

async fn call(h: &Harness, method: &str, uri: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let req = match body {
        Some(b) => req.header("content-type", "application/json").body(Body::from(b.to_string())).unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };
    let resp = h.app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, v)
}

async fn login(h: &Harness, user: &str) -> String {
    let (s, v) = call(h, "POST", "/api/login", None, Some(json!({"username": user, "password": seed::DEMO_PASSWORD}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v["token"].as_str().unwrap().to_string()
}

async fn transfer(h: &Harness, token: &str, from: u64, to: u64, cents: u64) -> (StatusCode, Value) {
    call(h, "POST", "/api/transfers", Some(token), Some(json!({"from_account": from, "to_account": to, "amount_cents": cents}))).await
}

fn total_cents(h: &Harness) -> u128 {
    let conn = h.state.db.lock().unwrap();
    load_bank(&conn).unwrap().accounts.iter().map(|a| a.balance as u128).sum()
}

fn error_code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}

#[tokio::test]
async fn given_running_server_when_health_then_ok() {
    let h = harness();
    let (s, v) = call(&h, "GET", "/api/health", None, None).await;
    assert_eq!((s, v["status"].as_str()), (StatusCode::OK, Some("ok")));
}

#[tokio::test]
async fn given_demo_user_when_login_then_token_returned() {
    let h = harness();
    let (s, v) = call(&h, "POST", "/api/login", None, Some(json!({"username":"ana","password":"demo1234"}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["user"]["display_name"], "Ana Torres");
    assert_eq!(v["token"].as_str().unwrap().len(), 64);
}

#[tokio::test]
async fn given_wrong_password_when_login_then_401() {
    let h = harness();
    let (s, v) = call(&h, "POST", "/api/login", None, Some(json!({"username":"ana","password":"x"}))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&v), "invalid_credentials");
}

#[tokio::test]
async fn given_no_token_when_listing_accounts_then_401() {
    let h = harness();
    let (s, v) = call(&h, "GET", "/api/accounts", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&v), "unauthenticated");
}

#[tokio::test]
async fn given_ana_when_listing_accounts_then_only_her_three_accounts_with_one_frozen() {
    let h = harness();
    let t = login(&h, "ana").await;
    let (s, v) = call(&h, "GET", "/api/accounts", Some(&t), None).await;
    assert_eq!(s, StatusCode::OK);
    let accts = v["accounts"].as_array().unwrap();
    assert_eq!(accts.len(), 3);
    assert_eq!(accts.iter().filter(|a| a["active"] == false).count(), 1);
    assert_eq!(accts[0]["balance_cents"], 500_000);
}

#[tokio::test]
async fn given_funds_when_transfer_then_balances_move_and_total_is_conserved() {
    let h = harness();
    let before = total_cents(&h);
    let t = login(&h, "ana").await;
    let (s, v) = transfer(&h, &t, 100, 200, 123_456).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["entry"]["amount_cents"], 123_456);
    assert_eq!(total_cents(&h), before);
    let (_, accts) = call(&h, "GET", "/api/accounts", Some(&t), None).await;
    assert_eq!(accts["accounts"][0]["balance_cents"], 500_000 - 123_456);
    assert_eq!(accts["accounts"][0]["daily_sent_cents"], 123_456);
    let tb = login(&h, "bruno").await;
    let (_, b) = call(&h, "GET", "/api/accounts", Some(&tb), None).await;
    assert_eq!(b["accounts"][0]["balance_cents"], 320_050 + 123_456);
}

#[tokio::test]
async fn given_transfer_when_listing_history_then_both_parties_see_it_with_direction() {
    let h = harness();
    let ta = login(&h, "ana").await;
    transfer(&h, &ta, 100, 200, 5_000).await;
    let (_, va) = call(&h, "GET", "/api/transfers", Some(&ta), None).await;
    assert_eq!(va["entries"][0]["direction"], "out");
    let tb = login(&h, "bruno").await;
    let (_, vb) = call(&h, "GET", "/api/transfers", Some(&tb), None).await;
    assert_eq!(vb["entries"][0]["direction"], "in");
    assert_eq!(vb["entries"][0]["amount_cents"], 5_000);
    let tc = login(&h, "carla").await;
    let (_, vc) = call(&h, "GET", "/api/transfers", Some(&tc), None).await;
    assert_eq!(vc["entries"].as_array().unwrap().len(), 0, "uninvolved users see nothing");
}

#[tokio::test]
async fn given_each_rejection_when_transfer_then_expected_status_code_and_state_untouched() {
    let h = harness();
    let ta = login(&h, "ana").await;
    {
        // Put account 300 right below the representable maximum to reach Overflow.
        let conn = h.state.db.lock().unwrap();
        conn.execute("UPDATE accounts SET balance = ?1 WHERE id = 300", [verified::model::MAX_BALANCE as i64 - 5])
            .unwrap();
    }
    let before = total_cents(&h);
    let cases: Vec<(&str, u64, u64, u64, StatusCode, &str)> = vec![
        ("zero", 100, 200, 0, StatusCode::UNPROCESSABLE_ENTITY, "zero_amount"),
        ("unknown destination", 100, 999, 10, StatusCode::NOT_FOUND, "account_not_found"),
        ("same account", 100, 100, 10, StatusCode::UNPROCESSABLE_ENTITY, "same_account"),
        ("not the owner", 200, 100, 10, StatusCode::FORBIDDEN, "not_owner"),
        ("frozen source", 102, 100, 10, StatusCode::CONFLICT, "source_frozen"),
        ("frozen destination", 100, 401, 10, StatusCode::CONFLICT, "destination_frozen"),
        ("insufficient", 100, 200, 500_001, StatusCode::CONFLICT, "insufficient_funds"),
        ("daily limit", 101, 200, 1_000_001, StatusCode::CONFLICT, "daily_limit_exceeded"),
        ("overflow", 100, 300, 10, StatusCode::CONFLICT, "destination_overflow"),
    ];
    for (name, from, to, cents, status, code) in cases {
        let (s, v) = transfer(&h, &ta, from, to, cents).await;
        assert_eq!((s, error_code(&v)), (status, code), "case: {name}");
    }
    assert_eq!(total_cents(&h), before + 0, "totals unchanged by rejections");
    let conn = h.state.db.lock().unwrap();
    let bank = load_bank(&conn).unwrap();
    assert_eq!(bank.accounts[0].balance, 500_000, "rejections left the source untouched");
    assert_eq!(bank.accounts[0].daily_sent, 0);
    assert!(bank.ledger.is_empty());
}

#[tokio::test]
async fn given_daily_limit_boundary_when_transfer_then_exact_limit_ok_and_one_more_cent_rejected() {
    let h = harness();
    let ta = login(&h, "ana").await;
    let (s, _) = transfer(&h, &ta, 101, 200, 1_000_000).await; // exactly the limit
    assert_eq!(s, StatusCode::CREATED);
    let (s, v) = transfer(&h, &ta, 101, 200, 1).await;
    assert_eq!((s, error_code(&v)), (StatusCode::CONFLICT, "daily_limit_exceeded"));
    h.clock.set(T0 + MILLIS_PER_DAY); // next day: the window resets (and the old session expired)
    let ta = login(&h, "ana").await;
    let (s, _) = transfer(&h, &ta, 101, 200, 1).await;
    assert_eq!(s, StatusCode::CREATED);
}

#[tokio::test]
async fn given_unauthenticated_caller_when_transfer_then_401_and_nothing_moves() {
    let h = harness();
    let before = total_cents(&h);
    let (s, v) = transfer(&h, "not-a-token", 100, 200, 10).await;
    assert_eq!((s, error_code(&v)), (StatusCode::UNAUTHORIZED, "unauthenticated"));
    let (s, _) = call(&h, "POST", "/api/transfers", None, Some(json!({"from_account":100,"to_account":200,"amount_cents":10}))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(total_cents(&h), before);
    assert!(load_bank(&h.state.db.lock().unwrap()).unwrap().ledger.is_empty());
}

#[tokio::test]
async fn given_malformed_body_when_transfer_then_400() {
    let h = harness();
    let t = login(&h, "ana").await;
    for body in [json!({"from_account":100}), json!({"from_account":100,"to_account":200,"amount_cents":-1}), json!({"from_account":100,"to_account":200,"amount_cents":1.5})] {
        let (s, v) = call(&h, "POST", "/api/transfers", Some(&t), Some(body)).await;
        assert_eq!((s, error_code(&v)), (StatusCode::BAD_REQUEST, "bad_request"));
    }
}

#[tokio::test]
async fn given_expired_session_when_transfer_then_401() {
    let h = harness();
    let t = login(&h, "ana").await;
    h.clock.set(T0 + 9 * 3_600_000);
    let (s, _) = transfer(&h, &t, 100, 200, 10).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn given_logged_out_token_when_listing_accounts_then_401() {
    let h = harness();
    let t = login(&h, "ana").await;
    let (s, _) = call(&h, "POST", "/api/logout", Some(&t), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = call(&h, "GET", "/api/accounts", Some(&t), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn given_payee_id_when_holder_lookup_then_name_without_balance() {
    let h = harness();
    let t = login(&h, "ana").await;
    let (s, v) = call(&h, "GET", "/api/accounts/200/holder", Some(&t), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["holder"], "Bruno Salas");
    assert!(v.get("balance_cents").is_none());
    let (s, _) = call(&h, "GET", "/api/accounts/9999/holder", Some(&t), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn given_receipt_file_when_requesting_verification_then_it_is_served_else_503() {
    let h = harness();
    let (s, v) = call(&h, "GET", "/api/verification", None, None).await;
    assert_eq!((s, error_code(&v)), (StatusCode::SERVICE_UNAVAILABLE, "receipt_missing"));

    let path = std::env::temp_dir().join(format!("pdd-test-receipt-{}.json", std::process::id()));
    std::fs::write(&path, r#"{"requirements":[{"id":"R1","status":"FORMALLY VERIFIED"}]}"#).unwrap();
    let mut state = h.state.clone();
    state.config.receipt_path = path.clone();
    let h2 = Harness { app: app(state.clone()), state, clock: h.clock.clone() };
    let (s, v) = call(&h2, "GET", "/api/verification", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["requirements"][0]["id"], "R1");
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn given_concurrent_transfers_when_all_complete_then_total_is_conserved_and_ledger_matches() {
    let h = harness();
    let before = total_cents(&h);
    let ta = login(&h, "ana").await;
    let mut tasks = Vec::new();
    for i in 0..20u64 {
        let app = h.app.clone();
        let ta = ta.clone();
        tasks.push(tokio::spawn(async move {
            let req = Request::builder()
                .method("POST")
                .uri("/api/transfers")
                .header("authorization", format!("Bearer {ta}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"from_account":100,"to_account":200,"amount_cents": 1_000 + i}).to_string()))
                .unwrap();
            app.oneshot(req).await.unwrap().status()
        }));
    }
    let mut ok = 0;
    for t in tasks {
        if t.await.unwrap() == StatusCode::CREATED {
            ok += 1;
        }
    }
    assert_eq!(ok, 20);
    assert_eq!(total_cents(&h), before);
    let bank = load_bank(&h.state.db.lock().unwrap()).unwrap();
    assert_eq!(bank.ledger.len(), 20);
    let ids: std::collections::HashSet<_> = bank.ledger.iter().map(|e| e.entry_id).collect();
    assert_eq!(ids.len(), 20, "entry ids are unique");
}

#[tokio::test]
async fn given_frontend_dir_when_requesting_root_then_index_html_is_served() {
    let h = harness();
    let resp = h.app.clone().oneshot(Request::builder().uri("/").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&bytes).to_lowercase().contains("<html"));
}
