//! Shared property-test kit: generators, an independent oracle and the checks.
//! Used by the verified-core property tests AND by the baseline comparison.
#![allow(dead_code)]

use proptest::prelude::*;
use verified::model::*;

#[derive(Debug, Clone)]
pub enum AmountMode {
    Literal(u64),
    BalanceOfSource(i8),
    LimitRemaining(i8),
    RoomAtDestination(i8),
}

#[derive(Debug, Clone)]
pub enum Op {
    Transfer { from: usize, to: usize, caller: u64, own: bool, wild: bool, amount: AmountMode },
    Deposit { idx: usize, amount: u64 },
    Withdraw { idx: usize, caller: u64, amount: u64 },
    NewDay,
}

pub fn amount_mode() -> impl Strategy<Value = AmountMode> {
    prop_oneof![
        3 => prop_oneof![1 => Just(0u64), 6 => 1u64..500, 4 => 500u64..100_000, 1 => any::<u64>(), 1 => (0u64..4).prop_map(|k| MAX_BALANCE - k)].prop_map(AmountMode::Literal),
        2 => (-2i8..=2).prop_map(AmountMode::BalanceOfSource),
        2 => (-2i8..=2).prop_map(AmountMode::LimitRemaining),
        2 => (-2i8..=2).prop_map(AmountMode::RoomAtDestination),
    ]
}

pub fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        8 => (0usize..7, 0usize..7, 0u64..5, prop::bool::weighted(0.8), prop::bool::weighted(0.1), amount_mode())
            .prop_map(|(from, to, caller, own, wild, amount)| Op::Transfer { from, to, caller, own, wild, amount }),
        1 => (0usize..7, prop_oneof![0u64..1000, any::<u64>()]).prop_map(|(idx, amount)| Op::Deposit { idx, amount }),
        1 => (0usize..7, 0u64..5, prop_oneof![0u64..100_000, any::<u64>()]).prop_map(|(idx, caller, amount)| Op::Withdraw { idx, caller, amount }),
        1 => Just(Op::NewDay),
    ]
}

pub fn account(i: usize) -> impl Strategy<Value = Account> {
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

pub fn bank() -> impl Strategy<Value = Bank> {
    (2usize..=6, prop_oneof![Just(1_000u64), Just(5_000), Just(1_000_000)]).prop_flat_map(|(n, limit)| {
        let accts: Vec<_> = (0..n).map(account).collect();
        accts.prop_map(move |accounts| Bank { accounts, ledger: vec![], daily_limit: limit })
    })
}

/// Independent oracle: written separately from `spec_first_error`, using i128.
pub fn oracle(b: &Bank, from: usize, to: usize, amount: u64, caller: u64) -> Option<TransferError> {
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

pub fn total_u128(b: &Bank) -> u128 {
    b.accounts.iter().map(|a| a.balance as u128).sum()
}

pub fn snapshot(b: &Bank) -> (Vec<Account>, Vec<LedgerEntry>, u64) {
    (b.accounts.clone(), b.ledger.clone(), b.daily_limit)
}

pub fn resolve(b: &Bank, from: usize, to: usize, mode: &AmountMode) -> u64 {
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


pub type Snapshot = (Vec<Account>, Vec<LedgerEntry>, u64);

/// Property identifiers (stable names used in results/baseline.json).
pub const PROPERTIES: [&str; 7] = [
    "P1-decision-matches-oracle",
    "P2-error-leaves-state-unchanged",
    "P3-total-money-conserved",
    "P4-balances-move-by-amount",
    "P5-daily-counter-grows-by-amount",
    "P6-ledger-appends-exact-entry",
    "P7-other-accounts-unchanged",
];

/// Checks one executed transfer and returns the properties it violated.
pub fn check_transfer(
    before: &Snapshot,
    bank: &Bank,
    r: &Result<(), TransferError>,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
    entry_id: u64,
    ts: u64,
) -> Vec<&'static str> {
    let mut bad = vec![];
    let pre = Bank { accounts: before.0.clone(), ledger: before.1.clone(), daily_limit: before.2 };
    let expected = oracle(&pre, from, to, amount, caller);
    if r.err() != expected {
        bad.push(PROPERTIES[0]);
    }
    match r {
        Err(_) => {
            if snapshot(bank) != *before {
                bad.push(PROPERTIES[1]);
            }
        }
        Ok(()) => {
            if from >= before.0.len() || to >= before.0.len() {
                return bad; // P1 already flagged: an accepted request with a bad index
            }
            if total_u128(bank) != total_u128(&pre) {
                bad.push(PROPERTIES[2]);
            }
            let bal_ok = bank.accounts.len() == before.0.len()
                && from != to
                && bank.accounts[from].balance as u128 + amount as u128 == before.0[from].balance as u128
                && bank.accounts[to].balance as u128 == before.0[to].balance as u128 + amount as u128;
            if !bal_ok {
                bad.push(PROPERTIES[3]);
            }
            if bank.accounts.len() != before.0.len()
                || bank.accounts[from].daily_sent as u128 != before.0[from].daily_sent as u128 + amount as u128
            {
                bad.push(PROPERTIES[4]);
            }
            let entry = LedgerEntry { entry_id, from_id: before.0[from].id, to_id: before.0[to].id, amount, timestamp: ts };
            if bank.ledger.len() != before.1.len() + 1
                || bank.ledger[..before.1.len()] != before.1[..]
                || bank.ledger.last() != Some(&entry)
            {
                bad.push(PROPERTIES[5]);
            }
            if bank.accounts.len() == before.0.len()
                && (0..before.0.len()).any(|i| i != from && i != to && bank.accounts[i] != before.0[i])
            {
                bad.push(PROPERTIES[6]);
            }
        }
    }
    bad
}
