//! Demo data. Initial balances enter the bank through the VERIFIED `deposit`.

use crate::trusted::auth::hash_password;
use crate::trusted::store::{init_schema, load_bank, persist_bank};
use rusqlite::{params, Connection};
use verified::model::{Account, Bank};
use verified::ops::deposit;

/// (id, username, display name)
pub const USERS: &[(u64, &str, &str)] =
    &[(1, "ana", "Ana Torres"), (2, "bruno", "Bruno Salas"), (3, "carla", "Carla Quispe"), (4, "diego", "Diego Rojas")];

pub const DEMO_PASSWORD: &str = "demo1234";
/// Daily limit per account: S/ 10,000.00 in cents.
pub const DAILY_LIMIT_CENTS: u64 = 1_000_000;

/// (account id, owner, label, initial cents, frozen)
pub const ACCOUNTS: &[(u64, u64, &str, u64, bool)] = &[
    (100, 1, "Cuenta Corriente", 500_000, false),
    (101, 1, "Cuenta de Ahorros", 1_250_000, false),
    (102, 1, "Depósito a Plazo", 3_000_000, true),
    (200, 2, "Cuenta Corriente", 320_050, false),
    (201, 2, "Cuenta de Ahorros", 80_000, false),
    (300, 3, "Cuenta Corriente", 1_500_000, false),
    (301, 3, "Cuenta de Ahorros", 25_075, false),
    (400, 4, "Cuenta Corriente", 10_000, false),
    (401, 4, "Cuenta Congelada", 5_000, true),
];

/// Creates the schema and, if the database is empty, the demo data.
pub fn seed_if_empty(conn: &mut Connection) -> rusqlite::Result<()> {
    init_schema(conn)?;
    let users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if users > 0 {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for (id, username, name) in USERS {
        let salt = format!("salt-{username}");
        tx.execute(
            "INSERT INTO users (id, username, display_name, salt, password_hash) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![*id as i64, username, name, salt, hash_password(&salt, DEMO_PASSWORD)],
        )?;
    }
    for (id, owner, label, _, _) in ACCOUNTS {
        tx.execute(
            "INSERT INTO accounts (id, owner_id, label, balance, active, daily_sent, daily_day) VALUES (?1, ?2, ?3, 0, 1, 0, 0)",
            params![*id as i64, *owner as i64, label],
        )?;
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES ('daily_limit', ?1)",
        [DAILY_LIMIT_CENTS as i64],
    )?;
    tx.commit()?;

    // Money enters the bank only through the verified `deposit`.
    let mut bank: Bank = load_bank(conn)?;
    for (i, (_, _, _, cents, _)) in ACCOUNTS.iter().enumerate() {
        deposit(&mut bank, i, *cents).expect("seed deposit is valid");
    }
    // Freeze after funding (a frozen account cannot receive deposits).
    for (i, (_, _, _, _, frozen)) in ACCOUNTS.iter().enumerate() {
        if *frozen {
            let a: &mut Account = &mut bank.accounts[i];
            a.active = false;
        }
    }
    persist_bank(conn, &bank)?;
    Ok(())
}
