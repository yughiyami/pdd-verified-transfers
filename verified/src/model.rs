//! Data model, specification functions and the money-conservation lemmas.
use vstd::prelude::*;

verus! {

/// Largest balance an account may hold. Equal to the largest value the trusted
/// store can represent (SQLite INTEGER is a signed 64-bit integer).
pub const MAX_BALANCE: u64 = 0x7FFF_FFFF_FFFF_FFFF;

/// A bank account. Balances and limits are integer cents.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Account {
    pub id: u64,
    pub owner: u64,
    pub balance: u64,
    pub active: bool,
    pub daily_sent: u64,
}

/// One immutable line of the ledger.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LedgerEntry {
    pub entry_id: u64,
    pub from_id: u64,
    pub to_id: u64,
    pub amount: u64,
    pub timestamp: u64,
}

/// Why a monetary operation was refused. The order of the variants is the
/// precedence used by `spec_first_error`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransferError {
    ZeroAmount,
    AccountNotFound,
    SameAccount,
    NotOwner,
    SourceFrozen,
    DestinationFrozen,
    InsufficientFunds,
    DailyLimitExceeded,
    Overflow,
}

/// The whole bank state handled by the verified core.
#[derive(Debug)]
pub struct Bank {
    pub accounts: Vec<Account>,
    pub ledger: Vec<LedgerEntry>,
    pub daily_limit: u64,
}

/// Ghost snapshot of a `Bank`, used in contracts of the trusted environment.
pub ghost struct BankView {
    pub accounts: Seq<Account>,
    pub ledger: Seq<LedgerEntry>,
    pub daily_limit: u64,
}

impl View for Bank {
    type V = BankView;

    open spec fn view(&self) -> BankView {
        BankView {
            accounts: self.accounts@,
            ledger: self.ledger@,
            daily_limit: self.daily_limit,
        }
    }
}

/// Sum of all balances (unbounded integer, so it can never overflow).
pub open spec fn total(s: Seq<Account>) -> int
    decreases s.len(),
{
    if s.len() == 0 {
        0
    } else {
        total(s.drop_last()) + s.last().balance as int
    }
}

/// Replacing one account changes the total by exactly the balance difference.
pub proof fn lemma_total_update(s: Seq<Account>, i: int, a: Account)
    requires
        0 <= i < s.len(),
    ensures
        total(s.update(i, a)) == total(s) - s[i].balance + a.balance,
    decreases s.len(),
{
    let t = s.update(i, a);
    if i == s.len() - 1 {
        assert(t.drop_last() =~= s.drop_last());
    } else {
        assert(t.drop_last() =~= s.drop_last().update(i, a));
        assert(t.last() == s.last());
        lemma_total_update(s.drop_last(), i, a);
    }
}

/// Replacing the balances of two distinct accounts by `amount` less / more
/// leaves the total unchanged (other fields of the accounts may change freely).
pub proof fn lemma_total_conserved_by_transfer(
    s: Seq<Account>,
    from: int,
    to: int,
    amount: int,
    new_from: Account,
    new_to: Account,
)
    requires
        0 <= from < s.len(),
        0 <= to < s.len(),
        from != to,
        new_from.balance == s[from].balance - amount,
        new_to.balance == s[to].balance + amount,
    ensures
        total(s.update(from, new_from).update(to, new_to)) == total(s),
{
    let debited = s.update(from, new_from);
    lemma_total_update(s, from, new_from);
    assert(debited[to] == s[to]);
    lemma_total_update(debited, to, new_to);
}

} // verus!
