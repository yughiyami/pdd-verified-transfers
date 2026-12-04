//! Verified request handler composed over a TRUSTED environment.
//!
//! `Env` is the trusted computing base (TCB) contract: session lookup, clock,
//! id generation and the atomic store. The backend implements `Env` in plain
//! Rust; Verus assumes those contracts and proves everything built on top.
use crate::model::*;
use crate::ops::*;
use vstd::prelude::*;

verus! {

/// Failure of the (trusted) durable store.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StoreError {
    Unavailable,
}

/// Why a request was not applied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HandlerError {
    Unauthenticated,
    Rejected(TransferError),
    Storage,
}

/// Trusted environment. Every method contract below is an ASSUMPTION that the
/// implementation (SQLite, sessions, clock) must meet; see docs/pdd/05-trust-cards.md.
pub trait Env {
    /// Ghost: the durable state currently committed in the store.
    spec fn committed(&self) -> BankView;

    /// Ghost: which user owns a session token, if the token is valid.
    spec fn session_user(&self, token: Seq<char>) -> Option<u64>;

    /// TCB-1 (auth): returns the user a valid token belongs to, nothing else.
    fn authenticate(&self, token: &str) -> (r: Option<u64>)
        ensures
            r == self.session_user(token@),
    ;

    /// TCB-2 (clock): current time in milliseconds since the Unix epoch.
    fn now(&self) -> (t: u64)
    ;

    /// TCB-3 (id generation): returns an id not used by any committed entry.
    fn next_entry_id(&mut self) -> (r: Result<u64, StoreError>)
        ensures
            final(self).committed() == old(self).committed(),
            r is Ok ==> forall|k: int|
                0 <= k < final(self).committed().ledger.len() ==> final(self).committed().ledger[k].entry_id
                    != r->Ok_0,
    ;

    /// TCB-4a (store load): returns exactly the committed state.
    fn load(&mut self) -> (r: Result<Bank, StoreError>)
        ensures
            r is Ok ==> r->Ok_0@ == final(self).committed(),
            final(self).committed() == old(self).committed(),
    ;

    /// TCB-4b (store persist): ONE atomic transaction. Either everything in
    /// `b` becomes the committed state, or nothing changes.
    fn persist(&mut self, b: &Bank) -> (r: Result<(), StoreError>)
        ensures
            r is Ok ==> final(self).committed() == b@,
            r is Err ==> final(self).committed() == old(self).committed(),
    ;
}

/// Authenticated transfer request: load -> verified core -> write back.
pub fn handle_transfer<E: Env>(
    env: &mut E,
    token: &str,
    from_id: u64,
    to_id: u64,
    amount: u64,
) -> (r: Result<LedgerEntry, HandlerError>)
    ensures
// [H01] Any failure leaves the durable state exactly as it was.
        r is Err ==> final(env).committed() == old(env).committed(),
        // [H02] An invalid session can never move money.
        old(env).session_user(token@) is None ==> r == Err::<LedgerEntry, HandlerError>(
            HandlerError::Unauthenticated,
        ),
        // [H03] Success only for an authenticated user who owns an active source
        //       account and satisfies every business condition.
        r is Ok ==> {
            &&& old(env).session_user(token@) is Some
            &&& exists|fi: int, ti: int|
                0 <= fi < old(env).committed().accounts.len() && 0 <= ti
                    < old(env).committed().accounts.len()
                    && old(env).committed().accounts[fi].id == from_id
                    && old(env).committed().accounts[ti].id == to_id && spec_allowed(
                    old(env).committed().accounts,
                    old(env).committed().daily_limit,
                    fi as usize,
                    ti as usize,
                    amount,
                    old(env).session_user(token@)->Some_0,
                )
        },
        // [H04] Total money in the bank is unchanged by a committed transfer.
        r is Ok ==> total(final(env).committed().accounts) == total(old(env).committed().accounts),
        // [H05] A committed transfer appends exactly the returned ledger entry.
        r is Ok ==> final(env).committed().ledger.len() == old(env).committed().ledger.len() + 1
            && final(env).committed().ledger.last() == r->Ok_0,
        // [H06] The returned entry records the requested amount.
        r is Ok ==> r->Ok_0.amount == amount && r->Ok_0.from_id == from_id && r->Ok_0.to_id == to_id,
{
    let caller = match env.authenticate(token) {
        Some(u) => u,
        None => {
            return Err(HandlerError::Unauthenticated);
        },
    };
    let ghost su = env.session_user(token@);
    let mut bank = match env.load() {
        Ok(b) => b,
        Err(_) => {
            return Err(HandlerError::Storage);
        },
    };
    let entry_id = match env.next_entry_id() {
        Ok(id) => id,
        Err(_) => {
            return Err(HandlerError::Storage);
        },
    };
    let timestamp = env.now();
    let from = match find_account(&bank.accounts, from_id) {
        Some(i) => i,
        None => {
            return Err(HandlerError::Rejected(TransferError::AccountNotFound));
        },
    };
    let to = match find_account(&bank.accounts, to_id) {
        Some(i) => i,
        None => {
            return Err(HandlerError::Rejected(TransferError::AccountNotFound));
        },
    };
    let ghost before = bank@;
    proof {
        assert(before.accounts[from as int].id == from_id);
        assert(before.accounts[to as int].id == to_id);
        assert(before == old(env).committed());
        assert(su == Some(caller));
    }
    match transfer(&mut bank, from, to, amount, caller, entry_id, timestamp) {
        Err(e) => {
            return Err(HandlerError::Rejected(e));
        },
        Ok(()) => {},
    }
    let entry = LedgerEntry { entry_id, from_id, to_id, amount, timestamp };
    match env.persist(&bank) {
        Ok(()) => {
            proof {
                assert(bank@.ledger.last() == entry);
                assert(spec_allowed(
                    before.accounts,
                    before.daily_limit,
                    from,
                    to,
                    amount,
                    caller,
                ));
                assert(old(env).session_user(token@) == su);
            }
            Ok(entry)
        },
        Err(_) => Err(HandlerError::Storage),
    }
}

} // verus!
