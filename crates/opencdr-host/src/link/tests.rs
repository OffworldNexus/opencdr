//! The close rule of the handoff (ADR-0001 decision 5): a scheduler that leaves its attempt by any path, a panic
//! included, closes the link, and a VM parked waiting for its turn wakes and stops instead of hanging the attempt.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::{CloseOnExit, Link, Turn};
use crate::testkit::TestResult;

/// How long a parked VM may take to wake before the test calls it a hang.
const WAKE_WITHIN: Duration = Duration::from_secs(10);

/// Starts a VM thread that waits for its turn, and returns the channel on which it reports whether the link closed
/// under it. The VM never gets the turn in these tests, so only the close can wake it.
fn parked_vm(link: &Arc<Link>) -> Receiver<bool> {
    let (sender, receiver) = mpsc::channel();
    let link = Arc::clone(link);
    std::thread::spawn(move || {
        let closed = link.await_turn(Turn::Decoder);
        // The test holds the receiver until it has its answer; a failed send only means it has given up.
        let _ = sender.send(closed);
    });
    receiver
}

/// Waits for the parked VM to report, and returns whether it woke with the link closed.
fn woke_closed(parked: &Receiver<bool>) -> TestResult {
    let closed = parked
        .recv_timeout(WAKE_WITHIN)
        .map_err(|err| format!("the parked VM did not wake: {err}"))?;
    if !closed {
        return Err("the VM woke, but the link was not closed".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_leaving_the_scheduler_scope_closes_the_link_and_wakes_a_parked_vm() -> TestResult {
    let link = Arc::new(Link::new());
    let parked = parked_vm(&link);
    // Give the VM time to reach its wait, so the close wakes a parked thread rather than a thread not yet started.
    std::thread::sleep(Duration::from_millis(50));
    {
        let _close = CloseOnExit(&link);
    }
    woke_closed(&parked)
}

#[test]
fn wall_2_a_panicking_scheduler_closes_the_link_and_wakes_a_parked_vm() -> TestResult {
    let link = Arc::new(Link::new());
    let parked = parked_vm(&link);
    std::thread::sleep(Duration::from_millis(50));
    let scheduler = {
        let link = Arc::clone(&link);
        std::thread::spawn(move || {
            let _close = CloseOnExit(&link);
            // `resume_unwind` unwinds like a panic (drop guards run) without the panic hook's message.
            std::panic::resume_unwind(Box::new("the scheduler fails"));
        })
    };
    if scheduler.join().is_ok() {
        return Err("the scheduler did not panic".to_owned());
    }
    woke_closed(&parked)
}
