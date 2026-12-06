//! IMG-4 (the honest text predicate is a strict subset of the verifier's): sweeps the predicate against the real verifier
//! module on single-character `CameraMake` texts. The sample is every change of the text class and of the combining
//! class across the whole code-point space, one code point either side of each change, plus every 97th code point:
//! about sixteen thousand characters. Whenever the predicate keeps a text, the verifier must accept the stream that
//! carries it. Two controls check that the verifier really refuses: a bidi override and a NUL.

mod common;

use std::collections::BTreeSet;

use common::TestResult;
use common::png::png_host;
use common::verify::{group_params, verifier_accepts};
use opencdr_ir::tables::text::{class, combining_class};
use opencdr_ir::{MetaField, MetaValue};
use opencdr_policy::MetaGroup;

/// Every code point the sweep checks: each class or combining-class change and its neighbours, every 97th, and no
/// surrogate (which is not a `char`, so no text can carry it).
fn sample() -> Vec<u32> {
    const SPACE: u32 = 0x11_0000;
    let mut set = BTreeSet::new();
    let mut previous = None;
    for cp in 0..SPACE {
        let key = (class(cp), combining_class(cp));
        if previous != Some(key) {
            set.insert(cp);
            set.insert(cp.saturating_sub(1));
            set.insert(cp.saturating_add(1));
        }
        previous = Some(key);
    }
    set.extend((0..SPACE).step_by(97));
    set.into_iter()
        .filter(|&cp| char::from_u32(cp).is_some())
        .collect()
}

#[test]
fn img_4_the_text_predicate_is_a_subset_of_the_real_verifier() -> TestResult {
    let host = png_host()?;
    let params = group_params(MetaGroup::Camera)?;
    let text_value = |text: &[u8]| MetaValue::Text(text.to_vec());

    // The controls: the verifier must refuse what no honest decoder may write.
    for (label, text) in [
        ("a bidi override", "\u{202E}".as_bytes().to_vec()),
        ("a NUL", vec![0]),
    ] {
        if verifier_accepts(&host, &params, MetaField::CameraMake, text_value(&text))? {
            return Err(format!("the verifier accepts {label}"));
        }
    }

    let (mut checked, mut kept, mut kept_and_accepted, mut accepted_only) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    let mut violations = Vec::new();
    for cp in sample() {
        let Some(character) = char::from_u32(cp) else {
            continue;
        };
        let text = character.to_string();
        let predicate = opencdr_metadata::is_valid_text(text.as_bytes());
        let verifier = verifier_accepts(
            &host,
            &params,
            MetaField::CameraMake,
            text_value(text.as_bytes()),
        )?;
        checked += 1;
        if predicate {
            kept += 1;
            if verifier {
                kept_and_accepted += 1;
            } else {
                violations.push(format!("U+{cp:04X}"));
            }
        } else if verifier {
            accepted_only += 1;
        }
    }
    eprintln!(
        "text sweep: {checked} characters, {kept} kept by the predicate ({kept_and_accepted} accepted by the verifier), \
         {accepted_only} accepted by the verifier but dropped by the predicate, {} violations",
        violations.len()
    );
    if checked < 15_000 {
        return Err(format!("the sample holds only {checked} characters"));
    }
    if violations.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the predicate keeps text the verifier refuses, first: {:?}",
            violations.iter().take(16).collect::<Vec<_>>()
        ))
    }
}
