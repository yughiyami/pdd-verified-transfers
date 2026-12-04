//! Property tests over the FULL pipeline: sessions -> verified handler ->
//! SQLite load/persist. Complements the pure-core properties in `verified`.

use backend::seed::{self, ACCOUNTS, USERS};
use backend::trusted::auth::create_session;
use backend::trusted::clock::{FixedClock, MILLIS_PER_DAY};
use backend::trusted::store::{load_bank, SqliteEnv};
use proptest::prelude::*;
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};
use verified::handler::{handle_transfer, HandlerError};

static CASES: AtomicUsize = AtomicUsize::new(0);
const NUM_CASES: u32 = 2_000;

#[derive(Debug, Clone)]
struct Req {
    user: usize,       // 0..4 valid users, 4 = bogus token
    from: usize,       // index into ACCOUNTS, 9 = unknown account
    to: usize,
    amount: u64,
}

fn req() -> impl Strategy<Value = Req> {
    (
        0usize..5,
        0usize..10,
        0usize..10,
        prop_oneof![1 => Just(0u64), 6 => 1u64..200_000, 2 => 200_000u64..2_000_000, 1 => any::<u64>()],
    )
        .prop_map(|(user, from, to, amount)| Req { user, from, to, amount })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: NUM_CASES, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn pipeline_conserves_money_and_errors_change_nothing(reqs in prop::collection::vec(req(), 1..15)) {
        CASES.fetch_add(1, Ordering::Relaxed);
        let mut conn = Connection::open_in_memory().unwrap();
        seed::seed_if_empty(&mut conn).unwrap();
        let clock = FixedClock::new(30_000 * MILLIS_PER_DAY);
        let tokens: Vec<String> = USERS.iter().map(|(id, _, _)| create_session(&conn, *id, clock.now_ms()).unwrap()).collect();
        let total0: u128 = load_bank(&conn).unwrap().accounts.iter().map(|a| a.balance as u128).sum();
        let mut ok_count = 0usize;
        for r in reqs {
            let before = load_bank(&conn).unwrap();
            let token = tokens.get(r.user).cloned().unwrap_or_else(|| "bogus".to_string());
            let id_of = |i: usize| ACCOUNTS.get(i).map_or(9_999, |a| a.0);
            let mut env = SqliteEnv::new(&mut conn, &clock);
            let res = handle_transfer(&mut env, &token, id_of(r.from), id_of(r.to), r.amount);
            let after = load_bank(&conn).unwrap();
            let total: u128 = after.accounts.iter().map(|a| a.balance as u128).sum();
            prop_assert_eq!(total, total0, "total money never changes");
            match res {
                Ok(entry) => {
                    ok_count += 1;
                    prop_assert_eq!(after.ledger.len(), before.ledger.len() + 1);
                    prop_assert_eq!(after.ledger.last().copied().unwrap(), entry);
                    // the authenticated user owns the source account
                    let owner = ACCOUNTS.iter().find(|a| a.0 == entry.from_id).unwrap().1;
                    prop_assert_eq!(owner, USERS[r.user].0);
                }
                Err(e) => {
                    prop_assert_eq!(&after.accounts, &before.accounts, "rejected request left accounts untouched");
                    prop_assert_eq!(&after.ledger, &before.ledger);
                    if r.user == 4 {
                        prop_assert_eq!(e, HandlerError::Unauthenticated);
                    }
                }
            }
        }
        let bank = load_bank(&conn).unwrap();
        prop_assert_eq!(bank.ledger.len(), ok_count);
        let ids: std::collections::HashSet<_> = bank.ledger.iter().map(|e| e.entry_id).collect();
        prop_assert_eq!(ids.len(), bank.ledger.len(), "ledger entry ids are unique");
    }
}

trait NowMs {
    fn now_ms(&self) -> u64;
}
impl NowMs for FixedClock {
    fn now_ms(&self) -> u64 {
        use backend::trusted::clock::Clock;
        self.now_millis()
    }
}

#[test]
fn zz_report_executed_cases() {
    println!("PROPTEST_CASES_EXECUTED backend/pipeline_properties={}", CASES.load(Ordering::Relaxed));
}
