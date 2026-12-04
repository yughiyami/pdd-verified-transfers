//! TRUST CARD TC-AUTH: users, passwords and session tokens.
//! Assumption: `lookup_session` returns `Some(user)` only for a token that was
//! issued by `create_session` to that user and has not expired. It fails
//! closed: any database error is reported as "no session".
//!
//! NOTE: demo-grade credentials (salted SHA-256); not production password storage.

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

pub const SESSION_TTL_MS: u64 = 8 * 60 * 60 * 1000;

fn sha256_hex(input: &[u8]) -> String {
    hex::encode(Sha256::digest(input))
}

pub fn hash_password(salt: &str, password: &str) -> String {
    sha256_hex(format!("{salt}:{password}").as_bytes())
}

pub fn hash_token(token: &str) -> String {
    sha256_hex(token.as_bytes())
}

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("OS randomness available");
    hex::encode(buf)
}

pub struct UserInfo {
    pub id: u64,
    pub username: String,
    pub display_name: String,
}

/// Checks credentials; constant behaviour for unknown user vs wrong password.
pub fn verify_credentials(conn: &Connection, username: &str, password: &str) -> Option<UserInfo> {
    let row: Option<(i64, String, String, String, String)> = conn
        .query_row(
            "SELECT id, username, display_name, salt, password_hash FROM users WHERE username = ?1",
            [username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .ok()
        .flatten();
    let (id, username, display_name, salt, stored) = row?;
    if hash_password(&salt, password) == stored {
        Some(UserInfo { id: id as u64, username, display_name })
    } else {
        None
    }
}

pub fn create_session(conn: &Connection, user_id: u64, now_ms: u64) -> rusqlite::Result<String> {
    let token = random_hex(32);
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        params![hash_token(&token), user_id as i64, (now_ms + SESSION_TTL_MS) as i64],
    )?;
    Ok(token)
}

pub fn lookup_session(conn: &Connection, token: &str, now_ms: u64) -> Option<u64> {
    conn.query_row(
        "SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires_at > ?2",
        params![hash_token(token), now_ms as i64],
        |r| r.get::<_, i64>(0),
    )
    .optional()
    .ok()
    .flatten()
    .map(|u| u as u64)
}

pub fn delete_session(conn: &Connection, token: &str) {
    let _ = conn.execute("DELETE FROM sessions WHERE token_hash = ?1", [hash_token(token)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trusted::store::init_schema;

    fn db_with_user() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        init_schema(&c).unwrap();
        c.execute(
            "INSERT INTO users (id, username, display_name, salt, password_hash) VALUES (7, 'ana', 'Ana', 's1', ?1)",
            [hash_password("s1", "secret")],
        )
        .unwrap();
        c
    }

    #[test]
    fn given_valid_credentials_when_verify_then_returns_user() {
        let c = db_with_user();
        let u = verify_credentials(&c, "ana", "secret").unwrap();
        assert_eq!(u.id, 7);
    }

    #[test]
    fn given_wrong_password_when_verify_then_none() {
        let c = db_with_user();
        assert!(verify_credentials(&c, "ana", "nope").is_none());
        assert!(verify_credentials(&c, "ghost", "secret").is_none());
    }

    #[test]
    fn given_issued_token_when_lookup_then_returns_its_user() {
        let c = db_with_user();
        let t = create_session(&c, 7, 1_000).unwrap();
        assert_eq!(lookup_session(&c, &t, 2_000), Some(7));
    }

    #[test]
    fn given_unknown_token_when_lookup_then_none() {
        let c = db_with_user();
        let _ = create_session(&c, 7, 1_000).unwrap();
        assert_eq!(lookup_session(&c, "deadbeef", 2_000), None);
        assert_eq!(lookup_session(&c, "", 2_000), None);
    }

    #[test]
    fn given_expired_token_when_lookup_then_none() {
        let c = db_with_user();
        let t = create_session(&c, 7, 1_000).unwrap();
        assert_eq!(lookup_session(&c, &t, 1_000 + SESSION_TTL_MS), None);
        assert_eq!(lookup_session(&c, &t, 1_000 + SESSION_TTL_MS - 1), Some(7));
    }

    #[test]
    fn given_logged_out_token_when_lookup_then_none() {
        let c = db_with_user();
        let t = create_session(&c, 7, 1_000).unwrap();
        delete_session(&c, &t);
        assert_eq!(lookup_session(&c, &t, 2_000), None);
    }

    #[test]
    fn given_closed_schema_when_lookup_then_fails_closed() {
        let c = db_with_user();
        let t = create_session(&c, 7, 1_000).unwrap();
        c.execute_batch("DROP TABLE sessions").unwrap();
        assert_eq!(lookup_session(&c, &t, 2_000), None);
    }
}
