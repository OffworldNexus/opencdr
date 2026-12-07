//! WALL-1: the reference's window contract. The step reads `min(frame_len, 4096)` bytes of the head and nothing
//! beyond, judges a `Rows` frame by its prefix and length alone, refuses a control frame that does not fit the
//! window whole, re-reads the parameters every step, and leaves the caller's state untouched on a refusal.

mod common;

use opencdr_ir::reference::{ReferenceVerifier, State};
use opencdr_ir::vectors::bytes::{Hdr, P, begin, end, frame_start, layout, raw, rows_of};
use opencdr_ir::{TAG_META, split_prefix};

fn gray_params() -> [u8; 32] {
    P::with_flags(layout(3)).bytes()
}

/// The state after an accepted `Begin` under `params`.
fn after_begin(params: &[u8]) -> State {
    let frame = begin();
    let len = u64::try_from(frame.len()).unwrap_or(0);
    ReferenceVerifier::step(params, &State::start(), &frame, len).unwrap_or_else(State::start)
}

#[test]
fn wall_1_frame_length_larger_than_the_head_is_refused_and_the_whole_head_accepted() {
    let params = gray_params();
    let state = after_begin(&params);
    let header = Hdr::still(1, 1, 3).frame();
    let len = u64::try_from(header.len()).unwrap_or(0);
    let short_head = header.get(..20).unwrap_or(&[]);
    assert_eq!(
        ReferenceVerifier::step(&params, &state, short_head, len),
        None,
        "a head of 20 bytes cannot carry a 36-byte frame"
    );
    assert!(
        ReferenceVerifier::step(&params, &state, &header, len).is_some(),
        "the whole frame in its head is accepted"
    );
}

#[test]
fn wall_1_a_head_shorter_than_eight_bytes_and_a_zero_length_frame_are_refused() {
    let params = gray_params();
    let begin_frame = begin();
    let len = u64::try_from(begin_frame.len()).unwrap_or(0);
    assert_eq!(
        ReferenceVerifier::step(
            &params,
            &State::start(),
            begin_frame.get(..5).unwrap_or(&[]),
            len
        ),
        None,
        "five bytes hold no prefix"
    );
    assert_eq!(
        ReferenceVerifier::step(&params, &State::start(), &[], 0),
        None,
        "a zero-length frame is below the eight-byte prefix"
    );
    assert!(
        ReferenceVerifier::step(&params, &State::start(), &begin_frame, len).is_some(),
        "the same Begin with its full head is accepted"
    );
}

#[test]
fn wall_1_a_control_frame_over_the_4096_byte_window_is_refused_even_with_its_head() {
    let params = gray_params();
    let state = after_begin(&params);
    let big = raw(TAG_META, &[0; 4100]);
    let len = u64::try_from(big.len()).unwrap_or(0);
    let head = big.get(..4096).unwrap_or(&[]);
    assert_eq!(
        ReferenceVerifier::step(&params, &state, head, len),
        None,
        "a control frame of 4,108 bytes does not fit the window"
    );
}

#[test]
fn wall_1_a_rows_frame_over_the_window_is_judged_by_its_prefix_and_length() {
    let params = P {
        max_width: 4097,
        max_height: 1,
        max_pixels: 4097,
        ..P::with_flags(layout(3))
    }
    .bytes();
    let header = Hdr::still(4097, 1, 3).frame();
    let header_len = u64::try_from(header.len()).unwrap_or(0);
    let state = after_begin(&params);
    let state = ReferenceVerifier::step(&params, &state, &header, header_len).unwrap_or(state);
    let state = ReferenceVerifier::step(&params, &state, &frame_start(0), 12).unwrap_or(state);
    let band = rows_of(4097);
    let len = u64::try_from(band.len()).unwrap_or(0);
    let head = band.get(..4096).unwrap_or(&[]);
    assert!(
        ReferenceVerifier::step(&params, &state, head, len).is_some(),
        "the band is 4,105 frame bytes, past the window, and is accepted from its prefix"
    );
    let short = band.get(..4095).unwrap_or(&[]);
    assert_eq!(
        ReferenceVerifier::step(&params, &state, short, len),
        None,
        "a head shorter than min(frame_len, 4096) is refused"
    );
}

#[test]
fn wall_1_bytes_beyond_the_frame_in_the_head_are_ignored() {
    let params = gray_params();
    let state = after_begin(&params);
    let header = Hdr::still(1, 1, 3).frame();
    let len = u64::try_from(header.len()).unwrap_or(0);
    let mut dirty = header.clone();
    dirty.extend_from_slice(&[0xEE; 100]);
    assert_eq!(
        ReferenceVerifier::step(&params, &state, &dirty, len),
        ReferenceVerifier::step(&params, &state, &header, len),
        "a dirty tail beyond the frame changes nothing"
    );
    assert!(
        split_prefix(&dirty).is_some(),
        "the prefix is read from the frame's own first bytes"
    );
}

#[test]
fn wall_1_the_parameters_are_reread_on_every_step() {
    let good = gray_params();
    let bad = P {
        version: 2,
        ..P::with_flags(layout(3))
    }
    .bytes();
    let state = after_begin(&good);
    let header = Hdr::still(1, 1, 3).frame();
    let len = u64::try_from(header.len()).unwrap_or(0);
    assert_eq!(
        ReferenceVerifier::step(&bad, &state, &header, len),
        None,
        "a version that drifts mid-stream refuses the next frame"
    );
    assert!(ReferenceVerifier::step(&good, &state, &header, len).is_some());
}

#[test]
fn wall_1_end_is_not_complete_before_the_end_frame() {
    let params = gray_params();
    let state = after_begin(&params);
    assert!(
        !ReferenceVerifier::end(&params, &state),
        "a stream that has only its Begin is not complete"
    );
    let end_frame = end();
    let len = u64::try_from(end_frame.len()).unwrap_or(0);
    assert_eq!(
        ReferenceVerifier::step(&params, &state, &end_frame, len),
        None,
        "an End before any header or page is refused"
    );
}
