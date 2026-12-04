//! Conventional example-based test suite, the kind an agent writes alongside
//! the naive implementation. The naive v0 passes all of it.

use baseline::naive::transfer;
use verified::model::*;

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
fn transfer_moves_money_between_accounts() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 0, 1, 20_000, 1, 1, 1_000), Ok(()));
    assert_eq!(b.accounts[0].balance, 30_000);
    assert_eq!(b.accounts[1].balance, 30_000);
}

#[test]
fn transfer_appends_one_ledger_entry() {
    let mut b = bank();
    transfer(&mut b, 0, 1, 20_000, 1, 7, 1_000).unwrap();
    assert_eq!(b.ledger.len(), 1);
    assert_eq!(
        b.ledger[0],
        LedgerEntry { entry_id: 7, from_id: 100, to_id: 101, amount: 20_000, timestamp: 1_000 }
    );
}

#[test]
fn insufficient_funds_is_rejected() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 0, 1, 60_000, 1, 1, 0), Err(TransferError::InsufficientFunds));
}

#[test]
fn zero_amount_is_rejected() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 0, 1, 0, 1, 1, 0), Err(TransferError::ZeroAmount));
}

#[test]
fn unknown_account_is_rejected() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 0, 9, 100, 1, 1, 0), Err(TransferError::AccountNotFound));
    assert_eq!(transfer(&mut b, 9, 0, 100, 1, 1, 0), Err(TransferError::AccountNotFound));
}

#[test]
fn only_the_owner_can_send() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 0, 1, 100, 2, 1, 0), Err(TransferError::NotOwner));
}

#[test]
fn frozen_source_is_rejected() {
    let mut b = bank();
    assert_eq!(transfer(&mut b, 2, 1, 100, 1, 1, 0), Err(TransferError::SourceFrozen));
}

#[test]
fn daily_limit_is_enforced() {
    let mut b = bank();
    b.accounts[0].balance = 500_000;
    assert_eq!(transfer(&mut b, 0, 1, 150_000, 1, 1, 0), Err(TransferError::DailyLimitExceeded));
}

#[test]
fn two_transfers_accumulate() {
    let mut b = bank();
    transfer(&mut b, 0, 1, 10_000, 1, 1, 0).unwrap();
    transfer(&mut b, 0, 1, 15_000, 1, 2, 0).unwrap();
    assert_eq!(b.accounts[0].balance, 25_000);
    assert_eq!(b.accounts[1].balance, 35_000);
    assert_eq!(b.ledger.len(), 2);
}

#[test]
fn total_money_is_conserved_on_success() {
    let mut b = bank();
    let before: u64 = b.accounts.iter().map(|a| a.balance).sum();
    transfer(&mut b, 0, 1, 12_345, 1, 1, 0).unwrap();
    let after: u64 = b.accounts.iter().map(|a| a.balance).sum();
    assert_eq!(before, after);
}
