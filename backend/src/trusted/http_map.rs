//! TRUST CARDS TC-HTTP (HTTP/JSON mapping) and TC-ERRMAP (error mapping).
//! Assumptions:
//!  * The JSON body is decoded faithfully: the numbers handed to the verified
//!    handler are exactly the numbers in the request (unknown fields, floats,
//!    negative numbers and strings are rejected).
//!  * Every verified error variant maps to one distinct, stable error code.

use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use verified::handler::HandlerError;
use verified::model::TransferError;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferRequest {
    pub from_account: u64,
    pub to_account: u64,
    /// Amount in integer cents.
    pub amount_cents: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub code: &'static str,
    pub message: &'static str,
}

pub fn parse_transfer(body: &[u8]) -> Option<TransferRequest> {
    serde_json::from_slice(body).ok()
}

pub fn error_code(e: &HandlerError) -> &'static str {
    match e {
        HandlerError::Unauthenticated => "unauthenticated",
        HandlerError::Storage => "storage_unavailable",
        HandlerError::Rejected(t) => match t {
            TransferError::ZeroAmount => "zero_amount",
            TransferError::AccountNotFound => "account_not_found",
            TransferError::SameAccount => "same_account",
            TransferError::NotOwner => "not_owner",
            TransferError::SourceFrozen => "source_frozen",
            TransferError::DestinationFrozen => "destination_frozen",
            TransferError::InsufficientFunds => "insufficient_funds",
            TransferError::DailyLimitExceeded => "daily_limit_exceeded",
            TransferError::Overflow => "destination_overflow",
        },
    }
}

pub fn error_message(e: &HandlerError) -> &'static str {
    match e {
        HandlerError::Unauthenticated => "Missing or invalid session",
        HandlerError::Storage => "The store is unavailable; nothing was changed",
        HandlerError::Rejected(t) => match t {
            TransferError::ZeroAmount => "Amount must be greater than zero",
            TransferError::AccountNotFound => "Account does not exist",
            TransferError::SameAccount => "Source and destination must differ",
            TransferError::NotOwner => "Only the owner can send from this account",
            TransferError::SourceFrozen => "Source account is frozen",
            TransferError::DestinationFrozen => "Destination account is frozen",
            TransferError::InsufficientFunds => "Insufficient funds",
            TransferError::DailyLimitExceeded => "Daily limit exceeded",
            TransferError::Overflow => "Destination balance would overflow",
        },
    }
}

pub fn error_status(e: &HandlerError) -> StatusCode {
    match e {
        HandlerError::Unauthenticated => StatusCode::UNAUTHORIZED,
        HandlerError::Storage => StatusCode::SERVICE_UNAVAILABLE,
        HandlerError::Rejected(t) => match t {
            TransferError::ZeroAmount | TransferError::SameAccount => StatusCode::UNPROCESSABLE_ENTITY,
            TransferError::AccountNotFound => StatusCode::NOT_FOUND,
            TransferError::NotOwner => StatusCode::FORBIDDEN,
            TransferError::SourceFrozen
            | TransferError::DestinationFrozen
            | TransferError::InsufficientFunds
            | TransferError::DailyLimitExceeded
            | TransferError::Overflow => StatusCode::CONFLICT,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all_errors() -> Vec<HandlerError> {
        use TransferError::*;
        let mut v = vec![HandlerError::Unauthenticated, HandlerError::Storage];
        for t in [
            ZeroAmount,
            AccountNotFound,
            SameAccount,
            NotOwner,
            SourceFrozen,
            DestinationFrozen,
            InsufficientFunds,
            DailyLimitExceeded,
            Overflow,
        ] {
            v.push(HandlerError::Rejected(t));
        }
        v
    }

    #[test]
    fn given_every_error_variant_when_mapped_then_codes_are_distinct() {
        let errs = all_errors();
        let codes: HashSet<_> = errs.iter().map(error_code).collect();
        assert_eq!(codes.len(), errs.len());
    }

    #[test]
    fn given_every_error_variant_when_mapped_then_status_is_a_client_or_server_error() {
        for e in all_errors() {
            assert!(error_status(&e).as_u16() >= 400, "{e:?}");
            assert!(!error_message(&e).is_empty());
        }
    }

    #[test]
    fn given_wellformed_json_when_parsed_then_numbers_are_preserved() {
        let r = parse_transfer(br#"{"from_account":100,"to_account":200,"amount_cents":12345}"#).unwrap();
        assert_eq!((r.from_account, r.to_account, r.amount_cents), (100, 200, 12345));
    }

    #[test]
    fn given_negative_float_string_or_extra_field_when_parsed_then_rejected() {
        for bad in [
            r#"{"from_account":1,"to_account":2,"amount_cents":-5}"#,
            r#"{"from_account":1,"to_account":2,"amount_cents":1.5}"#,
            r#"{"from_account":1,"to_account":2,"amount_cents":"10"}"#,
            r#"{"from_account":1,"to_account":2,"amount_cents":10,"caller":9}"#,
            r#"{"from_account":1,"to_account":2}"#,
            r#"{"from_account":1,"to_account":2,"amount_cents":18446744073709551616}"#,
        ] {
            assert!(parse_transfer(bad.as_bytes()).is_none(), "{bad}");
        }
    }
}
