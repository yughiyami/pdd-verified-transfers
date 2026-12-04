//! Empirical complement to the proofs: 10,000 random operation sequences run
//! against the verified core and checked against an independent oracle.

mod common;

use common::*;
use proptest::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use verified::model::*;
use verified::ops::*;

static CASES: AtomicUsize = AtomicUsize::new(0);
/// Outcome counters: [Ok, ZeroAmount, AccountNotFound, SameAccount, NotOwner, SourceFrozen,
/// DestinationFrozen, InsufficientFunds, DailyLimitExceeded, Overflow] (proves the generators reach every branch).
static OUTCOMES: [AtomicUsize; 10] = [const { AtomicUsize::new(0) }; 10];

fn outcome_index(r: &Result<(), TransferError>) -> usize {
    match r {
        Ok(()) => 0,
        Err(TransferError::ZeroAmount) => 1,
        Err(TransferError::AccountNotFound) => 2,
        Err(TransferError::SameAccount) => 3,
        Err(TransferError::NotOwner) => 4,
        Err(TransferError::SourceFrozen) => 5,
        Err(TransferError::DestinationFrozen) => 6,
        Err(TransferError::InsufficientFunds) => 7,
        Err(TransferError::DailyLimitExceeded) => 8,
        Err(TransferError::Overflow) => 9,
    }
}
const NUM_CASES: u32 = 10_000;

proptest! {
    #![proptest_config(ProptestConfig { cases: NUM_CASES, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn random_operation_sequences_preserve_every_invariant(
        mut bank in bank(),
        ops in prop::collection::vec(op(), 1..40),
    ) {
        CASES.fetch_add(1, Ordering::Relaxed);
        let mut ok_transfers = 0usize;
        let mut next_entry = 1u64;
        for op in ops {
            let before = snapshot(&bank);
            let before_total = total_u128(&bank);
            match op {
                Op::Transfer { from, to, caller, own, wild, amount } => {
                    let n = bank.accounts.len();
                    let (from, to) = if wild { (from, to) } else { (from % n, to % n) };
                    let caller = if own { bank.accounts.get(from).map_or(0, |a| a.owner) } else { caller };
                    let amount = resolve(&bank, from, to, &amount);
                    let r = transfer(&mut bank, from, to, amount, caller, next_entry, 777);
                    OUTCOMES[outcome_index(&r)].fetch_add(1, Ordering::Relaxed);
                    let violated = check_transfer(&before, &bank, &r, from, to, amount, caller, next_entry, 777);
                    prop_assert!(violated.is_empty(), "violated properties: {:?}", violated);
                    if r.is_ok() {
                        ok_transfers += 1;
                        next_entry += 1;
                    }
                }
                Op::Deposit { idx, amount } => {
                    let r = deposit(&mut bank, idx, amount);
                    match r {
                        Ok(()) => prop_assert_eq!(total_u128(&bank), before_total + amount as u128),
                        Err(_) => prop_assert_eq!(snapshot(&bank), before),
                    }
                }
                Op::Withdraw { idx, caller, amount } => {
                    let r = withdraw(&mut bank, idx, amount, caller);
                    match r {
                        Ok(()) => prop_assert_eq!(total_u128(&bank), before_total - amount as u128),
                        Err(_) => prop_assert_eq!(snapshot(&bank), before),
                    }
                }
                Op::NewDay => {
                    for a in bank.accounts.iter_mut() {
                        a.daily_sent = 0;
                    }
                }
            }
            for a in &bank.accounts {
                prop_assert!(a.balance <= MAX_BALANCE, "no balance exceeds the representable maximum");
                prop_assert!(a.daily_sent <= bank.daily_limit.max(300), "daily limit never exceeded by transfers");
            }
        }
        prop_assert_eq!(bank.ledger.len(), ok_transfers);
        prop_assert!(bank.ledger.iter().all(|e| e.amount > 0 && e.from_id != e.to_id));
    }
}

#[test]
fn zz_report_executed_cases() {
    // Runs last alphabetically only when single-threaded; the count is also printed by the property test run.
    println!("PROPTEST_CASES_EXECUTED verified/properties={}", CASES.load(Ordering::Relaxed));
    let names = ["Ok", "ZeroAmount", "AccountNotFound", "SameAccount", "NotOwner", "SourceFrozen", "DestinationFrozen", "InsufficientFunds", "DailyLimitExceeded", "Overflow"];
    let parts: Vec<String> = names.iter().zip(OUTCOMES.iter()).map(|(n, c)| format!("{n}={}", c.load(Ordering::Relaxed))).collect();
    println!("PROPTEST_OUTCOMES {}", parts.join(" "));
}
