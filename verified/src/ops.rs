//! Verified operations: pure decision (`decide_transfer`), `transfer`,
//! `deposit`, `withdraw` and `find_account`.
use crate::model::*;
use vstd::prelude::*;

verus! {

// ---------------------------------------------------------------------------
// Specification of a transfer
// ---------------------------------------------------------------------------

/// "If and only if" condition under which a transfer moves money.
pub open spec fn spec_allowed(
    s: Seq<Account>,
    limit: u64,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
) -> bool {
    amount > 0 && from < s.len() && to < s.len() && from != to && s[from as int].owner == caller
        && s[from as int].active && s[to as int].active && s[from as int].balance >= amount
        && s[from as int].daily_sent + amount <= limit && s[to as int].balance + amount
        <= MAX_BALANCE
}

/// The first failing condition, in precedence order.
pub open spec fn spec_first_error(
    s: Seq<Account>,
    limit: u64,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
) -> Option<TransferError> {
    if amount == 0 {
        Some(TransferError::ZeroAmount)
    } else if from >= s.len() || to >= s.len() {
        Some(TransferError::AccountNotFound)
    } else if from == to {
        Some(TransferError::SameAccount)
    } else if s[from as int].owner != caller {
        Some(TransferError::NotOwner)
    } else if !s[from as int].active {
        Some(TransferError::SourceFrozen)
    } else if !s[to as int].active {
        Some(TransferError::DestinationFrozen)
    } else if s[from as int].balance < amount {
        Some(TransferError::InsufficientFunds)
    } else if s[from as int].daily_sent + amount > limit {
        Some(TransferError::DailyLimitExceeded)
    } else if s[to as int].balance + amount > MAX_BALANCE {
        Some(TransferError::Overflow)
    } else {
        None
    }
}

/// The two specifications agree: no error exists exactly when it is allowed.
pub proof fn lemma_allowed_iff_no_error(
    s: Seq<Account>,
    limit: u64,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
)
    ensures
        spec_allowed(s, limit, from, to, amount, caller) <==> spec_first_error(
            s,
            limit,
            from,
            to,
            amount,
            caller,
        ) is None,
{
}

// ---------------------------------------------------------------------------
// Pure decision function
// ---------------------------------------------------------------------------

/// Decides whether a transfer may happen. Pure: reads state, changes nothing.
pub fn decide_transfer(
    accounts: &Vec<Account>,
    daily_limit: u64,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
) -> (r: Result<(), TransferError>)
    ensures
// [DT01] The decision is Ok if and only if every business condition holds.
        r is Ok <==> spec_allowed(accounts@, daily_limit, from, to, amount, caller),
        // [DT02] A refusal names the first failing condition.
        r is Err ==> Some(r->Err_0) == spec_first_error(
            accounts@,
            daily_limit,
            from,
            to,
            amount,
            caller,
        ),
{
    if amount == 0 {
        return Err(TransferError::ZeroAmount);
    }
    if from >= accounts.len() || to >= accounts.len() {
        return Err(TransferError::AccountNotFound);
    }
    if from == to {
        return Err(TransferError::SameAccount);
    }
    let src = accounts[from];
    let dst = accounts[to];
    if src.owner != caller {
        return Err(TransferError::NotOwner);
    }
    if !src.active {
        return Err(TransferError::SourceFrozen);
    }
    if !dst.active {
        return Err(TransferError::DestinationFrozen);
    }
    if src.balance < amount {
        return Err(TransferError::InsufficientFunds);
    }
    if (src.daily_sent as u128) + (amount as u128) > (daily_limit as u128) {
        return Err(TransferError::DailyLimitExceeded);
    }
    if (dst.balance as u128) + (amount as u128) > (MAX_BALANCE as u128) {
        return Err(TransferError::Overflow);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Transfer
// ---------------------------------------------------------------------------

/// Moves `amount` cents from account `from` to account `to` on behalf of
/// `caller`, or refuses without touching any state.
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
    let ghost old_accounts = bank.accounts@;
    match decide_transfer(&bank.accounts, bank.daily_limit, from, to, amount, caller) {
        Err(e) => {
            return Err(e);
        },
        Ok(()) => {},
    }
    let src = bank.accounts[from];
    let dst = bank.accounts[to];
    let new_src = Account {
        id: src.id,
        owner: src.owner,
        balance: src.balance - amount,
        active: src.active,
        daily_sent: src.daily_sent + amount,
    };
    let new_dst = Account {
        id: dst.id,
        owner: dst.owner,
        balance: dst.balance + amount,
        active: dst.active,
        daily_sent: dst.daily_sent,
    };
    bank.accounts.set(from, new_src);
    bank.accounts.set(to, new_dst);
    bank.ledger.push(
        LedgerEntry {
            entry_id,
            from_id: src.id,
            to_id: dst.id,
            amount,
            timestamp,
        },
    );
    proof {
        lemma_total_conserved_by_transfer(
            old_accounts,
            from as int,
            to as int,
            amount as int,
            new_src,
            new_dst,
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Deposit and withdrawal (money enters or leaves the bank)
// ---------------------------------------------------------------------------

pub open spec fn spec_deposit_allowed(s: Seq<Account>, idx: usize, amount: u64) -> bool {
    amount > 0 && idx < s.len() && s[idx as int].active && s[idx as int].balance + amount
        <= MAX_BALANCE
}

pub open spec fn spec_deposit_error(s: Seq<Account>, idx: usize, amount: u64) -> Option<
    TransferError,
> {
    if amount == 0 {
        Some(TransferError::ZeroAmount)
    } else if idx >= s.len() {
        Some(TransferError::AccountNotFound)
    } else if !s[idx as int].active {
        Some(TransferError::DestinationFrozen)
    } else if s[idx as int].balance + amount > MAX_BALANCE {
        Some(TransferError::Overflow)
    } else {
        None
    }
}

/// Credits `amount` cents to an active account.
pub fn deposit(bank: &mut Bank, idx: usize, amount: u64) -> (r: Result<(), TransferError>)
    ensures
// [D01] Ok if and only if the deposit conditions hold.
        r is Ok <==> spec_deposit_allowed(old(bank).accounts@, idx, amount),
        // [D02] The error is the first failing condition.
        r is Err ==> Some(r->Err_0) == spec_deposit_error(old(bank).accounts@, idx, amount),
        // [D03] On error nothing changes.
        r is Err ==> final(bank).accounts@ == old(bank).accounts@,
        // [D04] The ledger and the limit are never touched.
        final(bank).ledger@ == old(bank).ledger@ && final(bank).daily_limit == old(bank).daily_limit,
        // [D05] On success exactly one account changes, by exactly `amount`.
        r is Ok ==> final(bank).accounts@ == old(bank).accounts@.update(
            idx as int,
            Account {
                balance: (old(bank).accounts@[idx as int].balance + amount) as u64,
                ..old(bank).accounts@[idx as int]
            },
        ),
        // [D06] The bank total grows by exactly `amount`.
        r is Ok ==> total(final(bank).accounts@) == total(old(bank).accounts@) + amount,
{
    let ghost old_accounts = bank.accounts@;
    if amount == 0 {
        return Err(TransferError::ZeroAmount);
    }
    if idx >= bank.accounts.len() {
        return Err(TransferError::AccountNotFound);
    }
    let acct = bank.accounts[idx];
    if !acct.active {
        return Err(TransferError::DestinationFrozen);
    }
    if (acct.balance as u128) + (amount as u128) > (MAX_BALANCE as u128) {
        return Err(TransferError::Overflow);
    }
    let new_acct = Account {
        id: acct.id,
        owner: acct.owner,
        balance: acct.balance + amount,
        active: acct.active,
        daily_sent: acct.daily_sent,
    };
    bank.accounts.set(idx, new_acct);
    proof {
        lemma_total_update(old_accounts, idx as int, new_acct);
    }
    Ok(())
}

pub open spec fn spec_withdraw_allowed(s: Seq<Account>, idx: usize, amount: u64, caller: u64) -> bool {
    amount > 0 && idx < s.len() && s[idx as int].owner == caller && s[idx as int].active
        && s[idx as int].balance >= amount
}

pub open spec fn spec_withdraw_error(
    s: Seq<Account>,
    idx: usize,
    amount: u64,
    caller: u64,
) -> Option<TransferError> {
    if amount == 0 {
        Some(TransferError::ZeroAmount)
    } else if idx >= s.len() {
        Some(TransferError::AccountNotFound)
    } else if s[idx as int].owner != caller {
        Some(TransferError::NotOwner)
    } else if !s[idx as int].active {
        Some(TransferError::SourceFrozen)
    } else if s[idx as int].balance < amount {
        Some(TransferError::InsufficientFunds)
    } else {
        None
    }
}

/// Debits `amount` cents from an active account owned by `caller`.
pub fn withdraw(bank: &mut Bank, idx: usize, amount: u64, caller: u64) -> (r: Result<(), TransferError>)
    ensures
// [W01] Ok if and only if the withdrawal conditions hold.
        r is Ok <==> spec_withdraw_allowed(old(bank).accounts@, idx, amount, caller),
        // [W02] The error is the first failing condition.
        r is Err ==> Some(r->Err_0) == spec_withdraw_error(
            old(bank).accounts@,
            idx,
            amount,
            caller,
        ),
        // [W03] On error nothing changes.
        r is Err ==> final(bank).accounts@ == old(bank).accounts@,
        // [W04] The ledger and the limit are never touched.
        final(bank).ledger@ == old(bank).ledger@ && final(bank).daily_limit == old(bank).daily_limit,
        // [W05] On success exactly one account changes, by exactly `amount`.
        r is Ok ==> final(bank).accounts@ == old(bank).accounts@.update(
            idx as int,
            Account {
                balance: (old(bank).accounts@[idx as int].balance - amount) as u64,
                ..old(bank).accounts@[idx as int]
            },
        ),
        // [W06] The bank total shrinks by exactly `amount`.
        r is Ok ==> total(final(bank).accounts@) == total(old(bank).accounts@) - amount,
{
    let ghost old_accounts = bank.accounts@;
    if amount == 0 {
        return Err(TransferError::ZeroAmount);
    }
    if idx >= bank.accounts.len() {
        return Err(TransferError::AccountNotFound);
    }
    let acct = bank.accounts[idx];
    if acct.owner != caller {
        return Err(TransferError::NotOwner);
    }
    if !acct.active {
        return Err(TransferError::SourceFrozen);
    }
    if acct.balance < amount {
        return Err(TransferError::InsufficientFunds);
    }
    let new_acct = Account {
        id: acct.id,
        owner: acct.owner,
        balance: acct.balance - amount,
        active: acct.active,
        daily_sent: acct.daily_sent,
    };
    bank.accounts.set(idx, new_acct);
    proof {
        lemma_total_update(old_accounts, idx as int, new_acct);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Account lookup by public id
// ---------------------------------------------------------------------------

/// Finds the position of the account with this public id.
pub fn find_account(accounts: &Vec<Account>, id: u64) -> (r: Option<usize>)
    ensures
// [F01] A returned position really holds that id.
        r is Some ==> r->Some_0 < accounts@.len() && accounts@[r->Some_0 as int].id == id,
        // [F02] `None` means no account has that id.
        r is None ==> forall|j: int| 0 <= j < accounts@.len() ==> accounts@[j].id != id,
{
    let mut i: usize = 0;
    while i < accounts.len()
        invariant
            i <= accounts.len(),
            forall|j: int| 0 <= j < i ==> accounts@[j].id != id,
        decreases accounts.len() - i,
    {
        if accounts[i].id == id {
            return Some(i);
        }
        i += 1;
    }
    None
}

} // verus!
