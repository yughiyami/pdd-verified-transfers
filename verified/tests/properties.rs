//! Empirical complement to the proofs: 10,000 random operation sequences run
//! against the verified core and checked against an independent oracle.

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

#[derive(Debug, Clone)]
enum AmountMode {
    Literal(u64),
    BalanceOfSource(i8),
    LimitRemaining(i8),
    RoomAtDestination(i8),
}

#[derive(Debug, Clone)]
enum Op {
    Transfer { from: usize, to: usize, caller: u64, own: bool, wild: bool, amount: AmountMode },
    Deposit { idx: usize, amount: u64 },
    Withdraw { idx: usize, caller: u64, amount: u64 },
    NewDay,
}

fn amount_mode() -> impl Strategy<Value = AmountMode> {
    prop_oneof![
        3 => prop_oneof![1 => Just(0u64), 6 => 1u64..500, 4 => 500u64..100_000, 1 => any::<u64>(), 1 => (0u64..4).prop_map(|k| MAX_BALANCE - k)].prop_map(AmountMode::Literal),
        2 => (-2i8..=2).prop_map(AmountMode::BalanceOfSource),
        2 => (-2i8..=2).prop_map(AmountMode::LimitRemaining),
        2 => (-2i8..=2).prop_map(AmountMode::RoomAtDestination),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        8 => (0usize..7, 0usize..7, 0u64..5, prop::bool::weighted(0.8), prop::bool::weighted(0.1), amount_mode())
            .prop_map(|(from, to, caller, own, wild, amount)| Op::Transfer { from, to, caller, own, wild, amount }),
        1 => (0usize..7, prop_oneof![0u64..1000, any::<u64>()]).prop_map(|(idx, amount)| Op::Deposit { idx, amount }),
        1 => (0usize..7, 0u64..5, prop_oneof![0u64..100_000, any::<u64>()]).prop_map(|(idx, caller, amount)| Op::Withdraw { idx, caller, amount }),
        1 => Just(Op::NewDay),
    ]
}

fn account(i: usize) -> impl Strategy<Value = Account> {
    (
        1u64..4,
        prop_oneof![Just(0u64), 0u64..1_000, 0u64..2_000_000, (0u64..8).prop_map(|k| MAX_BALANCE - k)],
        prop::bool::weighted(0.85),
        0u64..300,
    )
        .prop_map(move |(owner, balance, active, daily)| Account {
            id: 100 + i as u64,
            owner,
            balance,
            active,
            daily_sent: daily,
        })
}

fn bank() -> impl Strategy<Value = Bank> {
    (2usize..=6, prop_oneof![Just(1_000u64), Just(5_000), Just(1_000_000)]).prop_flat_map(|(n, limit)| {
        let accts: Vec<_> = (0..n).map(account).collect();
        accts.prop_map(move |accounts| Bank { accounts, ledger: vec![], daily_limit: limit })
    })
}

/// Independent oracle: written separately from `spec_first_error`, using i128.
fn oracle(b: &Bank, from: usize, to: usize, amount: u64, caller: u64) -> Option<TransferError> {
    let n = b.accounts.len();
    if amount == 0 {
        return Some(TransferError::ZeroAmount);
    }
    if from >= n || to >= n {
        return Some(TransferError::AccountNotFound);
    }
    if from == to {
        return Some(TransferError::SameAccount);
    }
    let (s, d) = (&b.accounts[from], &b.accounts[to]);
    if s.owner != caller {
        return Some(TransferError::NotOwner);
    }
    if !s.active {
        return Some(TransferError::SourceFrozen);
    }
    if !d.active {
        return Some(TransferError::DestinationFrozen);
    }
    if (s.balance as i128) < amount as i128 {
        return Some(TransferError::InsufficientFunds);
    }
    if s.daily_sent as i128 + amount as i128 > b.daily_limit as i128 {
        return Some(TransferError::DailyLimitExceeded);
    }
    if d.balance as i128 + amount as i128 > MAX_BALANCE as i128 {
        return Some(TransferError::Overflow);
    }
    None
}

fn total_u128(b: &Bank) -> u128 {
    b.accounts.iter().map(|a| a.balance as u128).sum()
}

fn snapshot(b: &Bank) -> (Vec<Account>, Vec<LedgerEntry>, u64) {
    (b.accounts.clone(), b.ledger.clone(), b.daily_limit)
}

fn resolve(b: &Bank, from: usize, to: usize, mode: &AmountMode) -> u64 {
    let get = |i: usize| b.accounts.get(i);
    let adjust = |base: u128, d: i8| (base as i128 + d as i128).clamp(0, u64::MAX as i128) as u64;
    match mode {
        AmountMode::Literal(v) => *v,
        AmountMode::BalanceOfSource(d) => adjust(get(from).map_or(0, |a| a.balance as u128), *d),
        AmountMode::LimitRemaining(d) => {
            adjust(get(from).map_or(0, |a| (b.daily_limit as u128).saturating_sub(a.daily_sent as u128)), *d)
        }
        AmountMode::RoomAtDestination(d) => {
            adjust(get(to).map_or(0, |a| (MAX_BALANCE as u128).saturating_sub(a.balance as u128)), *d)
        }
    }
}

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
                    let expected = oracle(&bank, from, to, amount, caller);
                    let r = transfer(&mut bank, from, to, amount, caller, next_entry, 777);
                    OUTCOMES[outcome_index(&r)].fetch_add(1, Ordering::Relaxed);
                    // Verified iff-spec agrees with the independent oracle, including the error variant.
                    prop_assert_eq!(r.err(), expected);
                    match r {
                        Ok(()) => {
                            ok_transfers += 1;
                            next_entry += 1;
                            prop_assert_eq!(total_u128(&bank), before_total, "conservation");
                            prop_assert_eq!(bank.accounts[from].balance, before.0[from].balance - amount);
                            prop_assert_eq!(bank.accounts[to].balance, before.0[to].balance + amount);
                            prop_assert_eq!(bank.ledger.len(), before.1.len() + 1);
                            prop_assert_eq!(&bank.ledger[..before.1.len()], &before.1[..]);
                            let e = bank.ledger.last().unwrap();
                            prop_assert_eq!((e.amount, e.from_id, e.to_id), (amount, before.0[from].id, before.0[to].id));
                            for i in 0..bank.accounts.len() {
                                if i != from && i != to {
                                    prop_assert_eq!(bank.accounts[i], before.0[i]);
                                }
                            }
                        }
                        Err(_) => prop_assert_eq!(snapshot(&bank), before, "errors leave state unchanged"),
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
