//! Example-based tests of the verified core (executed code, ghost code erased).
//! Same scenarios as the baseline suite plus the error-precedence cases.

use verified::model::*;
use verified::ops::*;

fn bank() -> Bank {
    Bank {
        accounts: vec![
            Account { id: 100, owner: 1, balance: 50_000, active: true, daily_sent: 0 },
            Account { id: 101, owner: 2, balance: 10_000, active: true, daily_sent: 0 },
            Account { id: 102, owner: 1, balance: 70_000, active: false, daily_sent: 0 },
        ],
        ledger: vec![],
        daily_limit: 100_000,
    }
}

#[test]
fn given_funds_when_transfer_then_money_moves_and_ledger_has_one_entry() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 0, 1, 20_000, 1, 7, 1_000), Ok(()));
    assert_eq!((b.accounts[0].balance, b.accounts[1].balance), (30_000, 30_000));
    assert_eq!(b.accounts[0].daily_sent, 20_000);
    assert_eq!(b.ledger, vec![LedgerEntry { entry_id: 7, from_id: 100, to_id: 101, amount: 20_000, timestamp: 1_000 }]);
}

#[test]
fn given_each_failing_condition_when_transfer_then_matching_error_and_no_change() {
    use TransferError::*;
    let cases: Vec<(usize, usize, u64, u64, TransferError)> = vec![
        (0, 1, 0, 1, ZeroAmount),
        (0, 9, 10, 1, AccountNotFound),
        (9, 0, 10, 1, AccountNotFound),
        (0, 0, 10, 1, SameAccount),
        (0, 1, 10, 2, NotOwner),
        (2, 1, 10, 1, SourceFrozen),
        (0, 2, 10, 1, DestinationFrozen),
        (0, 1, 50_001, 1, InsufficientFunds),
    ];
    for (from, to, amount, caller, expected) in cases {
        let mut b = bank();
        assert_eq!(transfer(&mut b, from, to, amount, caller, 1, 0), Err(expected));
        assert_eq!(b.accounts, bank().accounts);
        assert!(b.ledger.is_empty());
    }
}

#[test]
fn given_daily_limit_boundary_when_transfer_then_limit_is_inclusive() {
    let mut b = bank();
    b.accounts[0].balance = 500_000;
    assert_eq!(transfer(&mut b, 0, 1, 100_000, 1, 1, 0), Ok(()), "exactly the limit is allowed");
    assert_eq!(transfer(&mut b, 0, 1, 1, 1, 2, 0), Err(TransferError::DailyLimitExceeded));
}

#[test]
fn given_destination_near_maximum_when_transfer_then_overflow_error_and_no_change() {
    let mut b = bank();
    b.accounts[1].balance = MAX_BALANCE - 5;
    assert_eq!(transfer(&mut b, 0, 1, 6, 1, 1, 0), Err(TransferError::Overflow));
    assert_eq!(b.accounts[1].balance, MAX_BALANCE - 5);
    assert_eq!(b.accounts[0].balance, 50_000);
    assert_eq!(transfer(&mut b, 0, 1, 5, 1, 1, 0), Ok(()));
    assert_eq!(b.accounts[1].balance, MAX_BALANCE);
}

#[test]
fn given_precedence_conflicts_when_transfer_then_first_failing_condition_wins() {
    let mut b = bank();
    // zero amount beats unknown account; self-transfer beats not-owner.
    assert_eq!(transfer(&mut b, 9, 9, 0, 1, 1, 0), Err(TransferError::ZeroAmount));
    assert_eq!(transfer(&mut b, 1, 1, 5, 1, 1, 0), Err(TransferError::SameAccount));
    // not-owner beats frozen source and insufficient funds.
    assert_eq!(transfer(&mut b, 2, 1, 999_999, 2, 1, 0), Err(TransferError::NotOwner));
}

#[test]
fn given_deposit_and_withdraw_when_applied_then_total_changes_by_exactly_the_amount() {
    let mut b = bank();
    let total = |b: &Bank| b.accounts.iter().map(|a| a.balance as u128).sum::<u128>();
    let t0 = total(&b);
    assert_eq!(deposit(&mut b, 0, 1_000), Ok(()));
    assert_eq!(total(&b), t0 + 1_000);
    assert_eq!(withdraw(&mut b, 0, 400, 1), Ok(()));
    assert_eq!(total(&b), t0 + 600);
    assert_eq!(withdraw(&mut b, 0, 400, 2), Err(TransferError::NotOwner));
    assert_eq!(deposit(&mut b, 2, 5), Err(TransferError::DestinationFrozen));
}

#[test]
fn given_ids_when_find_account_then_position_or_none() {
    let b = bank();
    assert_eq!(find_account(&b.accounts, 101), Some(1));
    assert_eq!(find_account(&b.accounts, 555), None);
}
