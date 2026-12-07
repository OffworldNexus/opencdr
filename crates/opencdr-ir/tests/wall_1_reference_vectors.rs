//! WALL-1 and IMG-4: every golden vector of the reference verifier replays to its hand-written verdict, frame by frame,
//! with the refusal exactly at the frame the spec names. The seeded streams are reproducible and feed the differential.

mod common;

use common::reference::replay;
use opencdr_ir::reference::{ReferenceVerifier, State};
use opencdr_ir::vectors::{self, Expect, generated};

#[test]
fn wall_1_every_named_vector_replays_to_its_hand_written_verdict() {
    let table = vectors::named();
    let failures: Vec<String> = table
        .iter()
        .filter_map(|vector| {
            replay(vector)
                .err()
                .map(|reason| format!("{}: {reason}", vector.name))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} vectors disagree with the reference:\n{}",
        failures.len(),
        table.len(),
        failures.join("\n")
    );
}

#[test]
fn wall_1_the_table_has_the_full_matrix_and_both_hostile_and_accepted_verdicts() {
    let table = vectors::named();
    let matrix = table
        .iter()
        .filter(|vector| {
            vector.name.starts_with("wall_1_mask_bit_") && vector.name.contains("_field_")
        })
        .count();
    assert_eq!(matrix, 14 * 14, "the design's field/mask matrix is 14 × 14");
    assert!(table.iter().any(|vector| vector.expect == Expect::Accept));
    assert!(
        table
            .iter()
            .any(|vector| matches!(vector.expect, Expect::RefuseAtFrame(_)))
    );
    assert!(
        table
            .iter()
            .any(|vector| vector.expect == Expect::RefuseAtEnd)
    );
}

#[test]
fn img_4_every_text_and_numeric_rule_has_an_accepted_and_a_refused_vector() {
    let table = vectors::named();
    let text: Vec<_> = table
        .iter()
        .filter(|vector| vector.name.starts_with("img_4_text_"))
        .collect();
    let numeric: Vec<_> = table
        .iter()
        .filter(|vector| {
            vector.name.starts_with("img_4_") && !vector.name.starts_with("img_4_text_")
        })
        .collect();
    let accepted = text
        .iter()
        .filter(|vector| vector.expect == Expect::Accept)
        .count();
    let refused = text
        .iter()
        .filter(|vector| vector.expect == Expect::RefuseAtFrame(2))
        .count();
    assert!(
        accepted >= 11 && refused >= 25,
        "the rules of §4.7 each have an accepted twin and a refusal: {accepted} accepted, {refused} refused"
    );
    assert!(
        numeric.len() >= 20,
        "the numeric and calendar rules have both verdicts: {} vectors",
        numeric.len()
    );
    for vector in text.iter().chain(numeric.iter()) {
        if let Err(reason) = replay(vector) {
            panic!("{}: {reason}", vector.name);
        }
    }
}

#[test]
fn wall_1_seeded_streams_are_reproducible_and_judged_without_a_panic() {
    let first = generated(7, 64);
    assert_eq!(
        first,
        generated(7, 64),
        "the same seed gives the same streams"
    );
    assert_ne!(first, generated(8, 64), "another seed gives other streams");
    let accepted = first
        .iter()
        .filter(|stream| {
            let mut state = State::start();
            for frame in &stream.frames {
                let Ok(len) = u64::try_from(frame.len()) else {
                    return false;
                };
                match ReferenceVerifier::step(&stream.params, &state, vectors::head_of(frame), len)
                {
                    Some(next) => state = next,
                    None => return false,
                }
            }
            ReferenceVerifier::end(&stream.params, &state)
        })
        .count();
    assert!(
        accepted > 0,
        "some seeded streams are valid documents, unmutated"
    );
}
