//! SEC-1 (a host fault never takes the process down): a panic inside a call becomes the `internal-error` outcome, and the
//! caller keeps running. The bindings call every disarm through `guarded`; this is the test of that guard.

use std::panic::resume_unwind;

use opencdr::{Outcome, guarded};

#[test]
fn sec_1_a_panic_inside_a_call_is_an_internal_error_and_the_process_lives() {
    let outcome = guarded(|| resume_unwind(Box::new("a forced fault")));
    let Outcome::Rejected(rejected) = outcome else {
        unreachable!("a panic must not produce a disarmed or usage outcome");
    };
    assert_eq!(rejected.code, "internal-error");
    assert_eq!(rejected.key, None);
    assert!(!rejected.render.contains("forced fault"));
}

#[test]
fn sec_1_a_call_that_returns_is_passed_through_unchanged() {
    let outcome = guarded(Outcome::internal);
    assert_eq!(outcome, Outcome::internal());
}
