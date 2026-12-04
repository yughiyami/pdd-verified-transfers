//! Naive v0 transfer. Plausible, readable, and passes the usual example tests.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: u64,
    pub owner: u64,
    pub balance: u64, // cents
    pub active: bool,
    pub daily_sent: u64, // cents sent today
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerEntry {
    pub entry_id: u64,
    pub from_id: u64,
    pub to_id: u64,
    pub amount: u64,
    pub timestamp: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug)]
pub struct Bank {
    pub accounts: Vec<Account>,
    pub ledger: Vec<LedgerEntry>,
    pub daily_limit: u64,
}

pub fn transfer(
    bank: &mut Bank,
    from: usize,
    to: usize,
    amount: u64,
    caller: u64,
    entry_id: u64,
    ts: u64,
) -> Result<(), TransferError> {
    if amount == 0 {
        return Err(TransferError::ZeroAmount);
    }
    if from >= bank.accounts.len() || to >= bank.accounts.len() {
        return Err(TransferError::AccountNotFound);
    }
    if bank.accounts[from].owner != caller {
        return Err(TransferError::NotOwner);
    }
    if !bank.accounts[from].active {
        return Err(TransferError::SourceFrozen);
    }
    if bank.accounts[from].balance < amount {
        return Err(TransferError::InsufficientFunds);
    }
    let over_limit = bank.accounts[from].daily_sent + amount >= bank.daily_limit;
    let new_from_balance = bank.accounts[from].balance - amount;
    let new_to_balance = bank.accounts[to].balance.wrapping_add(amount);
    bank.accounts[from].balance = new_from_balance;
    if over_limit {
        return Err(TransferError::DailyLimitExceeded);
    }
    bank.accounts[to].balance = new_to_balance;
    bank.ledger.push(LedgerEntry {
        entry_id,
        from_id: bank.accounts[from].id,
        to_id: bank.accounts[to].id,
        amount,
        timestamp: ts,
    });
    Ok(())
}
