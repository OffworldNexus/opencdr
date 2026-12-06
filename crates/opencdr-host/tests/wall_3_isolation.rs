//! WALL-3: nothing leaks between documents. One host serves documents in turn, and each identify run gets
//! a fresh store, instance and buffers, so a refused or trapped document never changes the answer for the
//! next one.

mod common;

use common::{TestResult, standard_host};
use opencdr_core::FormatId;
use opencdr_host::IdentifyOutcome;

const PNG_HEAD: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn named(outcome: &IdentifyOutcome) -> Option<FormatId> {
    match outcome {
        IdentifyOutcome::Identified(id) => Some(*id),
        IdentifyOutcome::Refused(_) => None,
    }
}

#[test]
fn wall_3_a_refused_document_does_not_change_the_next_answer() -> TestResult {
    let host = standard_host()?;
    let before = named(&host.identify(&PNG_HEAD));
    let junk = host.identify(b"not an image at all");
    if named(&junk).is_some() {
        return Err("junk bytes were named as a format".to_owned());
    }
    let after = named(&host.identify(&PNG_HEAD));
    if before != Some(FormatId::Png) || after != before {
        return Err("a refused document changed the answer for the next one".to_owned());
    }
    Ok(())
}
