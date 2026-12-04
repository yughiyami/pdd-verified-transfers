//! TRUST CARD TC-STORE: SQLite load / persist with an atomic transaction.
//!
//! Assumptions (the `Env` contract in `verified::handler`):
//!  * `load` returns exactly the committed accounts and ledger (ordered).
//!  * `persist` is ONE transaction: afterwards the committed state is exactly
//!    the given bank, or (on error) it is exactly what it was before.
//!  * The caller holds an exclusive lock on the connection, so no other writer
//!    interleaves between `load` and `persist`.

use crate::trusted::{auth, clock::Clock, idgen};
use rusqlite::{params, Connection};
use verified::handler::{Env, StoreError};
use verified::model::{Account, Bank, LedgerEntry};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
    id            INTEGER PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,
    display_name  TEXT NOT NULL,
    salt          TEXT NOT NULL,
    password_hash TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS accounts (
    id         INTEGER PRIMARY KEY,
    owner_id   INTEGER NOT NULL REFERENCES users(id),
    label      TEXT NOT NULL DEFAULT '',
    balance    INTEGER NOT NULL CHECK (balance >= 0),
    active     INTEGER NOT NULL CHECK (active IN (0, 1)),
    daily_sent INTEGER NOT NULL DEFAULT 0 CHECK (daily_sent >= 0),
    daily_day  INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS ledger (
    seq       INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id  INTEGER NOT NULL UNIQUE,
    from_id   INTEGER NOT NULL REFERENCES accounts(id),
    to_id     INTEGER NOT NULL REFERENCES accounts(id),
    amount    INTEGER NOT NULL CHECK (amount > 0),
    timestamp INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES users(id),
    expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
";

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)
}

pub fn load_bank(conn: &Connection) -> rusqlite::Result<Bank> {
    let mut accounts = Vec::new();
    let mut stmt =
        conn.prepare("SELECT id, owner_id, balance, active, daily_sent FROM accounts ORDER BY id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Account {
            id: r.get::<_, i64>(0)? as u64,
            owner: r.get::<_, i64>(1)? as u64,
            balance: r.get::<_, i64>(2)? as u64,
            active: r.get::<_, i64>(3)? != 0,
            daily_sent: r.get::<_, i64>(4)? as u64,
        })
    })?;
    for row in rows {
        accounts.push(row?);
    }
    let mut ledger = Vec::new();
    let mut stmt = conn
        .prepare("SELECT entry_id, from_id, to_id, amount, timestamp FROM ledger ORDER BY seq")?;
    let rows = stmt.query_map([], |r| {
        Ok(LedgerEntry {
            entry_id: r.get::<_, i64>(0)? as u64,
            from_id: r.get::<_, i64>(1)? as u64,
            to_id: r.get::<_, i64>(2)? as u64,
            amount: r.get::<_, i64>(3)? as u64,
            timestamp: r.get::<_, i64>(4)? as u64,
        })
    })?;
    for row in rows {
        ledger.push(row?);
    }
    let daily_limit: i64 = conn
        .query_row("SELECT value FROM settings WHERE key = 'daily_limit'", [], |r| r.get(0))?;
    Ok(Bank { accounts, ledger, daily_limit: daily_limit as u64 })
}

/// Writes `bank` in ONE transaction (accounts rows + newly appended ledger entries).
pub fn persist_bank(conn: &mut Connection, bank: &Bank) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for a in &bank.accounts {
        let changed = tx.execute(
            "UPDATE accounts SET balance = ?2, active = ?3, daily_sent = ?4 WHERE id = ?1",
            params![a.id as i64, a.balance as i64, a.active as i64, a.daily_sent as i64],
        )?;
        if changed != 1 {
            return Err(rusqlite::Error::StatementChangedRows(changed));
        }
    }
    let stored: i64 = tx.query_row("SELECT COUNT(*) FROM ledger", [], |r| r.get(0))?;
    for e in bank.ledger.iter().skip(stored as usize) {
        tx.execute(
            "INSERT INTO ledger (entry_id, from_id, to_id, amount, timestamp) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![e.entry_id as i64, e.from_id as i64, e.to_id as i64, e.amount as i64, e.timestamp as i64],
        )?;
    }
    tx.commit()
}

/// Per-request environment handed to the verified handler.
pub struct SqliteEnv<'a> {
    pub conn: &'a mut Connection,
    pub clock: &'a dyn Clock,
}

impl<'a> SqliteEnv<'a> {
    pub fn new(conn: &'a mut Connection, clock: &'a dyn Clock) -> Self {
        SqliteEnv { conn, clock }
    }

    /// Daily-limit window rollover (part of TC-CLOCK): resets the per-day
    /// counters of accounts whose last window is not today. Runs BEFORE the
    /// verified handler, in its own statement.
    pub fn rollover_daily_counters(&self) -> rusqlite::Result<usize> {
        self.conn.execute(
            "UPDATE accounts SET daily_sent = 0, daily_day = ?1 WHERE daily_day != ?1",
            [self.clock.day() as i64],
        )
    }
}

impl Env for SqliteEnv<'_> {
    fn authenticate(&self, token: &str) -> Option<u64> {
        auth::lookup_session(self.conn, token, self.clock.now_millis())
    }

    fn now(&self) -> u64 {
        self.clock.now_millis()
    }

    fn next_entry_id(&mut self) -> Result<u64, StoreError> {
        idgen::next_entry_id(self.conn).map_err(|_| StoreError::Unavailable)
    }

    fn load(&mut self) -> Result<Bank, StoreError> {
        load_bank(self.conn).map_err(|_| StoreError::Unavailable)
    }

    fn persist(&mut self, b: &Bank) -> Result<(), StoreError> {
        persist_bank(self.conn, b).map_err(|_| StoreError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trusted::clock::{FixedClock, MILLIS_PER_DAY};

    fn seeded() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        init_schema(&c).unwrap();
        c.execute_batch(
            "INSERT INTO users (id, username, display_name, salt, password_hash) VALUES (1,'a','A','s','h'),(2,'b','B','s','h');
             INSERT INTO accounts (id, owner_id, label, balance, active, daily_sent, daily_day) VALUES
               (10,1,'x',1000,1,0,0),(20,2,'y',500,1,0,0);
             INSERT INTO settings (key, value) VALUES ('daily_limit', 100000);",
        )
        .unwrap();
        c
    }

    #[test]
    fn given_committed_state_when_load_then_returns_exactly_it() {
        let c = seeded();
        let b = load_bank(&c).unwrap();
        assert_eq!(b.accounts.len(), 2);
        assert_eq!(b.accounts[0], Account { id: 10, owner: 1, balance: 1000, active: true, daily_sent: 0 });
        assert_eq!(b.accounts[1].balance, 500);
        assert!(b.ledger.is_empty());
        assert_eq!(b.daily_limit, 100_000);
    }

    #[test]
    fn given_modified_bank_when_persist_then_load_returns_the_same_bank() {
        let mut c = seeded();
        let mut b = load_bank(&c).unwrap();
        b.accounts[0].balance = 900;
        b.accounts[1].balance = 600;
        b.accounts[0].daily_sent = 100;
        b.ledger.push(LedgerEntry { entry_id: 1, from_id: 10, to_id: 20, amount: 100, timestamp: 42 });
        persist_bank(&mut c, &b).unwrap();
        let again = load_bank(&c).unwrap();
        assert_eq!(again.accounts, b.accounts);
        assert_eq!(again.ledger, b.ledger);
    }

    #[test]
    fn given_failure_midway_when_persist_then_nothing_is_committed() {
        let mut c = seeded();
        let before = load_bank(&c).unwrap();
        // The ledger insert will fail AFTER the account updates ran in the same tx.
        c.execute_batch(
            "CREATE TRIGGER boom BEFORE INSERT ON ledger BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
        )
        .unwrap();
        let mut b = before.clone_for_test();
        b.accounts[0].balance = 1;
        b.accounts[1].balance = 1499;
        b.ledger.push(LedgerEntry { entry_id: 1, from_id: 10, to_id: 20, amount: 999, timestamp: 1 });
        assert!(persist_bank(&mut c, &b).is_err());
        let after = load_bank(&c).unwrap();
        assert_eq!(after.accounts, before.accounts, "account rows must be rolled back");
        assert!(after.ledger.is_empty());
    }

    #[test]
    fn given_unknown_account_when_persist_then_error_and_rollback() {
        let mut c = seeded();
        let before = load_bank(&c).unwrap();
        let mut b = before.clone_for_test();
        b.accounts[0].balance = 7;
        b.accounts.push(Account { id: 99, owner: 1, balance: 1, active: true, daily_sent: 0 });
        assert!(persist_bank(&mut c, &b).is_err());
        assert_eq!(load_bank(&c).unwrap().accounts, before.accounts);
    }

    #[test]
    fn given_new_day_when_rollover_then_daily_counters_reset() {
        let mut c = seeded();
        c.execute("UPDATE accounts SET daily_sent = 777, daily_day = 5", []).unwrap();
        let clock = FixedClock::new(5 * MILLIS_PER_DAY + 1);
        let env = SqliteEnv::new(&mut c, &clock);
        env.rollover_daily_counters().unwrap();
        assert_eq!(load_bank(env.conn).unwrap().accounts[0].daily_sent, 777, "same day keeps counter");
        clock.set(6 * MILLIS_PER_DAY);
        env.rollover_daily_counters().unwrap();
        assert_eq!(load_bank(env.conn).unwrap().accounts[0].daily_sent, 0, "new day resets counter");
    }

    trait CloneForTest {
        fn clone_for_test(&self) -> Bank;
    }
    impl CloneForTest for Bank {
        fn clone_for_test(&self) -> Bank {
            Bank { accounts: self.accounts.clone(), ledger: self.ledger.clone(), daily_limit: self.daily_limit }
        }
    }
}
