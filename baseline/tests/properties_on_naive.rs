//! Runs the SAME property kit used for the verified core against the naive
//! implementation and reports which properties it violates. This test never
//! fails by itself: its output (a JSON line) is consumed by scripts/baseline.py.

#[path = "../../verified/tests/common/mod.rs"]
mod common;

use baseline::naive::transfer;
use common::*;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Config, TestRunner};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use verified::model::*;
use verified::ops::{deposit, withdraw};

const CASES: usize = 10_000;

#[test]
fn run_properties_on_naive_transfer() {
    std::panic::set_hook(Box::new(|_| {})); // overflow panics are recorded, not printed
    let mut runner = TestRunner::new(Config { failure_persistence: None, ..Config::default() });
    let strategy = (bank(), proptest::collection::vec(op(), 1..40));
    let mut violated_cases: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut first_case: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut panics = 0usize;
    let mut panic_first: Option<usize> = None;
    for case in 1..=CASES {
        let (mut b, ops) = strategy.new_tree(&mut runner).unwrap().current();
        let mut seen: Vec<&'static str> = vec![];
        let mut next_entry = 1u64;
        let mut panicked = false;
        for op in ops {
            let before = snapshot(&b);
            match op {
                Op::Transfer { from, to, caller, own, wild, amount } => {
                    let n = b.accounts.len();
                    let (from, to) = if wild { (from, to) } else { (from % n, to % n) };
                    let caller = if own { b.accounts.get(from).map_or(0, |a| a.owner) } else { caller };
                    let amount = resolve(&b, from, to, &amount);
                    let r = catch_unwind(AssertUnwindSafe(|| transfer(&mut b, from, to, amount, caller, next_entry, 777)));
                    match r {
                        Err(_) => {
                            panicked = true;
                            break;
                        }
                        Ok(res) => {
                            for p in check_transfer(&before, &b, &res, from, to, amount, caller, next_entry, 777) {
                                if !seen.contains(&p) {
                                    seen.push(p);
                                }
                            }
                            if res.is_ok() {
                                next_entry += 1;
                            }
                        }
                    }
                }
                Op::Deposit { idx, amount } => {
                    let _ = deposit(&mut b, idx, amount);
                }
                Op::Withdraw { idx, caller, amount } => {
                    let _ = withdraw(&mut b, idx, amount, caller);
                }
                Op::NewDay => b.accounts.iter_mut().for_each(|a| a.daily_sent = 0),
            }
        }
        if panicked {
            panics += 1;
            panic_first.get_or_insert(case);
        }
        for p in seen {
            *violated_cases.entry(p).or_insert(0) += 1;
            first_case.entry(p).or_insert(case);
        }
    }
    let result = serde_json::json!({
        "cases": CASES,
        "violated_cases": violated_cases,
        "first_violating_case": first_case,
        "cases_with_panic": panics,
        "first_panic_case": panic_first,
        "properties_checked": PROPERTIES,
    });
    println!("BASELINE_PROPERTY_RESULT {result}");
}
