//! Verified core of the bank-transfer application.
//!
//! The same source is (a) verified by `cargo verus verify` and (b) compiled by
//! a plain `cargo build` for the backend, where all ghost code is erased.

pub mod model;
pub mod ops;
pub mod handler;
