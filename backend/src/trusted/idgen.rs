//! TRUST CARD TC-IDGEN: ledger entry id generation.
//! Assumption: returned id is not used by any committed ledger entry.

use rusqlite::Connection;

pub fn next_entry_id(conn: &Connection) -> rusqlite::Result<u64> {
    let max: i64 = conn.query_row("SELECT COALESCE(MAX(entry_id), 0) FROM ledger", [], |r| r.get(0))?;
    Ok(max as u64 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trusted::store::init_schema;

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        init_schema(&c).unwrap();
        c
    }

    #[test]
    fn given_empty_ledger_when_next_id_then_returns_one() {
        let c = db();
        assert_eq!(next_entry_id(&c).unwrap(), 1);
    }

    #[test]
    fn given_ledger_with_entries_when_next_id_then_id_is_unused() {
        let c = db();
        c.execute_batch(
            "INSERT INTO users (id, username, display_name, salt, password_hash) VALUES (1,'a','A','s','h');
             INSERT INTO accounts (id, owner_id, balance, active) VALUES (1,1,0,1),(2,1,0,1);",
        )
        .unwrap();
        for id in [1, 5, 9] {
            c.execute(
                "INSERT INTO ledger (entry_id, from_id, to_id, amount, timestamp) VALUES (?1, 1, 2, 10, 0)",
                [id],
            )
            .unwrap();
        }
        let next = next_entry_id(&c).unwrap();
        assert_eq!(next, 10);
        let used: i64 = c
            .query_row("SELECT COUNT(*) FROM ledger WHERE entry_id = ?1", [next as i64], |r| r.get(0))
            .unwrap();
        assert_eq!(used, 0);
    }
}
