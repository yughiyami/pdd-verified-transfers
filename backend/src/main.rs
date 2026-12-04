use backend::trusted::clock::SystemClock;
use backend::trusted::store::init_schema;
use backend::{app, seed, AppConfig, AppState};
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[tokio::main]
async fn main() {
    let db_path = std::env::var("BANK_DB").unwrap_or_else(|_| "bank.db".into());
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3000);
    let frontend_dir = PathBuf::from(std::env::var("FRONTEND_DIR").unwrap_or_else(|_| "frontend".into()));
    let receipt_path = PathBuf::from(
        std::env::var("RECEIPT_PATH").unwrap_or_else(|_| "results/receipt.json".into()),
    );

    let mut conn = Connection::open(&db_path).expect("open database");
    init_schema(&conn).expect("schema");
    seed::seed_if_empty(&mut conn).expect("seed");

    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        clock: Arc::new(SystemClock),
        config: AppConfig { frontend_dir, receipt_path },
    };
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.expect("bind");
    println!("Bank demo listening on http://127.0.0.1:{port}  (db: {db_path})");
    axum::serve(listener, app(state)).await.expect("serve");
}
