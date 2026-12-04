//! Naive v0 transfer: plausible, readable, and passes the usual example tests.
//!
//! It is the same logic as the original `main` commit, ported to the shared
//! `verified` types so that THE SAME specification can be applied to it.
//! The `ensures` clauses are identical to `verified::ops::transfer`; Verus
//! therefore tells us what the naive version gets wrong (docs/pdd/10-before-after.md).
//! This crate is excluded from the CI verification gate on purpose.
use verified::model::*;
#[cfg(verus_only)]
use verified::ops::{spec_allowed, spec_first_error};
use vstd::prelude::*;

verus! {

pub fn transfer(
    bank: &mut Bank,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
    entry_id: u64,
    timestamp: u64,
) -> (r: Result<(), TransferError>)
    ensures
// [T01] Ok if and only if every business condition holds.
        r is Ok <==> spec_allowed(
            old(bank).accounts@,
            old(bank).daily_limit,
            from,
            to,
            amount,
            caller,
        ),
        // [T02] The error is the first failing condition (precedence).
        r is Err ==> Some(r->Err_0) == spec_first_error(
            old(bank).accounts@,
            old(bank).daily_limit,
            from,
            to,
            amount,
            caller,
        ),
        // [T03] The daily limit is never modified.
        final(bank).daily_limit == old(bank).daily_limit,
        // [T04] On error the accounts are completely unchanged.
        r is Err ==> final(bank).accounts@ == old(bank).accounts@,
        // [T05] On error the ledger is completely unchanged.
        r is Err ==> final(bank).ledger@ == old(bank).ledger@,
        // [T06] On success the number of accounts is unchanged.
        r is Ok ==> final(bank).accounts@.len() == old(bank).accounts@.len(),
        // [T07] On success the source loses exactly `amount`.
        r is Ok ==> final(bank).accounts@[from as int].balance == old(bank).accounts@[from as int].balance
            - amount,
        // [T08] On success the destination gains exactly `amount`.
        r is Ok ==> final(bank).accounts@[to as int].balance == old(bank).accounts@[to as int].balance
            + amount,
        // [T09] On success the source's daily counter grows by exactly `amount`.
        r is Ok ==> final(bank).accounts@[from as int].daily_sent == old(bank).accounts@[from as int].daily_sent
            + amount,
        // [T10] The source keeps its identity, owner and active flag.
        r is Ok ==> final(bank).accounts@[from as int].id == old(bank).accounts@[from as int].id
            && final(bank).accounts@[from as int].owner == old(bank).accounts@[from as int].owner
            && final(bank).accounts@[from as int].active == old(bank).accounts@[from as int].active,
        // [T11] The destination keeps everything except its balance.
        r is Ok ==> final(bank).accounts@[to as int].id == old(bank).accounts@[to as int].id
            && final(bank).accounts@[to as int].owner == old(bank).accounts@[to as int].owner
            && final(bank).accounts@[to as int].active == old(bank).accounts@[to as int].active
            && final(bank).accounts@[to as int].daily_sent == old(bank).accounts@[to as int].daily_sent,
        // [T12] Every other account is unchanged.
        r is Ok ==> forall|i: int|
            0 <= i < old(bank).accounts@.len() && i != from as int && i != to as int
                ==> final(bank).accounts@[i] == old(bank).accounts@[i],
        // [T13] Total money in the bank never changes.
        r is Ok ==> total(final(bank).accounts@) == total(old(bank).accounts@),
        // [T14] Exactly one ledger entry is appended.
        r is Ok ==> final(bank).ledger@.len() == old(bank).ledger@.len() + 1,
        // [T15] Previous ledger history is preserved (append-only).
        r is Ok ==> final(bank).ledger@.take(old(bank).ledger@.len() as int) == old(bank).ledger@,
        // [T16] The new entry records exactly this transfer.
        r is Ok ==> final(bank).ledger@.last() == (LedgerEntry {
            entry_id: entry_id,
            from_id: old(bank).accounts@[from as int].id,
            to_id: old(bank).accounts@[to as int].id,
            amount: amount,
            timestamp: timestamp,
        }),
{
    if amount == 0 {
        return Err(TransferError::ZeroAmount);
    }
    if from >= bank.accounts.len() || to >= bank.accounts.len() {
        return Err(TransferError::AccountNotFound);
    }
    let src = bank.accounts[from];
    let dst = bank.accounts[to];
    if src.owner != caller {
        return Err(TransferError::NotOwner);
    }
    if !src.active {
        return Err(TransferError::SourceFrozen);
    }
    if src.balance < amount {
        return Err(TransferError::InsufficientFunds);
    }
    let projected = src.daily_sent + amount;
    let over_limit = (projected as u128) >= (bank.daily_limit as u128);
    let new_from_balance = src.balance - amount;
    let new_to_balance = dst.balance.wrapping_add(amount);
    let debited = Account {
        id: src.id,
        owner: src.owner,
        balance: new_from_balance,
        active: src.active,
        daily_sent: src.daily_sent,
    };
    let credited = Account {
        id: dst.id,
        owner: dst.owner,
        balance: new_to_balance,
        active: dst.active,
        daily_sent: dst.daily_sent,
    };
    bank.accounts.set(from, debited);
    if over_limit {
        return Err(TransferError::DailyLimitExceeded);
    }
    bank.accounts.set(to, credited);
    bank.ledger.push(
        LedgerEntry {
            entry_id,
            from_id: bank.accounts[from].id,
            to_id: bank.accounts[to].id,
            amount,
            timestamp,
        },
    );
    Ok(())
}

} // verus!
