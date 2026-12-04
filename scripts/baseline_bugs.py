"""Catalogue of the realistic bugs in the naive v0 transfer (baseline/src/naive.rs).

`edits` turn the naive text into the corrected text (applied in order). The
corrected text is the reference used to build "only bug Bk" variants: every
other bug fixed, bug Bk present. `proof_edits` only add ghost code (a lemma
call) that Verus needs to discharge the conservation clause for CORRECT code;
they never change runtime behaviour and are not applied to the pristine naive.rs.
"""

BUGS = [
    dict(
        id="B1", title="Silent wrap-around when crediting the destination",
        edits=[("    let new_to_balance = dst.balance.wrapping_add(amount);\n",
                "    if (dst.balance as u128) + (amount as u128) > (MAX_BALANCE as u128) {\n"
                "        return Err(TransferError::Overflow);\n    }\n"
                "    let new_to_balance = dst.balance + amount;\n")],
    ),
    dict(
        id="B2", title="Self-transfer creates money (read-compute-write on the same account)",
        edits=[("    let src = bank.accounts[from];\n",
                "    if from == to {\n        return Err(TransferError::SameAccount);\n    }\n"
                "    let src = bank.accounts[from];\n")],
    ),
    dict(
        id="B3", title="Daily-limit error is detected AFTER the source was already debited (no rollback)",
        edits=[("    bank.accounts.set(from, debited);\n    if over_limit {\n"
                "        return Err(TransferError::DailyLimitExceeded);\n    }\n",
                "    bank.accounts.set(from, debited);\n"),
               ("    let new_from_balance = src.balance - amount;\n",
                "    if over_limit {\n        return Err(TransferError::DailyLimitExceeded);\n    }\n"
                "    let new_from_balance = src.balance - amount;\n")],
    ),
    dict(
        id="B4", title="Daily limit off by one (a transfer reaching exactly the limit is rejected)",
        edits=[("    let over_limit = (projected as u128) >= (bank.daily_limit as u128);\n",
                "    let over_limit = (projected as u128) > (bank.daily_limit as u128);\n")],
    ),
    dict(
        id="B5", title="Frozen destination account is never checked",
        edits=[("    if src.balance < amount {\n",
                "    if !dst.active {\n        return Err(TransferError::DestinationFrozen);\n    }\n"
                "    if src.balance < amount {\n")],
    ),
    dict(
        id="B6", title="Daily counter is never updated (limit can be bypassed by repetition)",
        edits=[("        daily_sent: src.daily_sent,\n",
                "        daily_sent: src.daily_sent + amount,\n")],
    ),
    dict(
        id="B7", title="Unchecked addition daily_sent + amount can overflow (panic in debug, wrap in release)",
        edits=[("    let projected = src.daily_sent + amount;\n",
                "    let projected = (src.daily_sent as u128) + (amount as u128);\n")],
    ),
]

PROOF_EDITS = [
    ("{\n    if amount == 0 {\n        return Err(TransferError::ZeroAmount);\n    }\n    if from >= bank.accounts.len()",
     "{\n    let ghost old_accounts = bank.accounts@;\n    if amount == 0 {\n        return Err(TransferError::ZeroAmount);\n    }\n    if from >= bank.accounts.len()"),
    ("    bank.accounts.set(to, credited);\n",
     "    bank.accounts.set(to, credited);\n    proof {\n        lemma_total_conserved_by_transfer(\n            old_accounts, from as int, to as int, amount as int, debited, credited,\n        );\n    }\n"),
]
