//! Backend of the PDD bank-transfer demo.
//!
//! * `trusted/` is the Trusted Computing Base (TCB): everything Verus assumes.
//! * `routes.rs` is thin untrusted glue between HTTP and the verified core.
//! * Money logic lives ONLY in the `verified` crate.

pub mod routes;
pub mod seed;
pub mod trusted;

pub use routes::{app, AppConfig, AppState};
