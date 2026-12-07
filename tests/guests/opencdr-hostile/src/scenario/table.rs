//! The scenario table: every id, its name, what produces its outcome, and the rule it violates. The host test maps each
//! id to its policy and its expected code; this table is the one list of ids.

/// What produces a scenario's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The honest control: it must be disarmed.
    Honest,
    /// The verifier refuses a frame or the end of the stream (`invalid-ir`).
    Verifier,
    /// The host refuses a frame by its size before the verifier sees it (`invalid-ir`).
    Frame,
    /// The host refuses an import call (a decoder's bad pointer or length: `malformed-input`).
    Import,
    /// A host record: memory or fuel (`memory-exceeded` or `fuel-exceeded`).
    Limit,
    /// The decoder's status word, mapped by the status table.
    Status,
    /// The success word, checked by the host after the verifier's `End` or without it.
    Report,
}

/// One scenario: its id, its name, its source and the rule its outcome comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenario {
    /// The scenario byte.
    pub id: u8,
    /// The scenario's name.
    pub name: &'static str,
    /// What produces the outcome.
    pub source: Source,
    /// The rule the scenario violates, or the outcome it checks.
    pub rule: &'static str,
}

/// Every scenario, by id.
#[rustfmt::skip]
pub const SCENARIOS: &[Scenario] = &[
    Scenario { id: 0, name: "honest", source: Source::Honest, rule: "a canonical 2 × 2 page of the policy's layout is disarmed" },
    Scenario { id: 1, name: "rows_before_header", source: Source::Verifier, rule: "Rows only after the page's header" },
    Scenario { id: 2, name: "frame_start_before_header", source: Source::Verifier, rule: "FrameStart only after the page's header" },
    Scenario { id: 3, name: "second_begin", source: Source::Verifier, rule: "Begin is the first frame only" },
    Scenario { id: 4, name: "end_twice", source: Source::Verifier, rule: "nothing follows End" },
    Scenario { id: 5, name: "unknown_tag", source: Source::Verifier, rule: "every tag is a frame of IR v1" },
    Scenario { id: 6, name: "wrong_body_len", source: Source::Verifier, rule: "a frame's body is exactly its declared length" },
    Scenario { id: 7, name: "trailing_bytes_in_frame", source: Source::Verifier, rule: "a fixed-width frame's body is exactly its fields" },
    Scenario { id: 8, name: "truncated_header", source: Source::Verifier, rule: "a frame is whole: its header is 28 bytes" },
    Scenario { id: 9, name: "frame_under_eight_bytes", source: Source::Frame, rule: "a frame is at least its 8-byte prefix" },
    Scenario { id: 10, name: "frame_over_band", source: Source::Frame, rule: "a frame is at most 8 + BAND_BYTES bytes" },
    Scenario { id: 11, name: "rows_length_not_derived", source: Source::Verifier, rule: "Rows length is derived from the header's geometry" },
    Scenario { id: 12, name: "missing_rows", source: Source::Verifier, rule: "End only after the declared frame's rows" },
    Scenario { id: 13, name: "width_zero", source: Source::Verifier, rule: "a side is 1 to 65 535" },
    Scenario { id: 14, name: "width_65536", source: Source::Verifier, rule: "a side is 1 to 65 535" },
    Scenario { id: 15, name: "pixels_over_max_pixels", source: Source::Verifier, rule: "width × height is at most the policy's max_pixels" },
    Scenario { id: 16, name: "layout_not_the_policys", source: Source::Verifier, rule: "the layout is the policy's" },
    Scenario { id: 17, name: "alpha_twin_without_flag", source: Source::Verifier, rule: "the alpha twin is allowed only under channels = auto" },
    Scenario { id: 18, name: "colour_not_the_policys", source: Source::Verifier, rule: "the colour space is the policy's" },
    Scenario { id: 19, name: "colour_reserved", source: Source::Verifier, rule: "colour space codes 3 to 8 are reserved" },
    Scenario { id: 20, name: "pages_without_flag", source: Source::Verifier, rule: "more than one page only when the kind is pages" },
    Scenario { id: 21, name: "frames_without_animation", source: Source::Verifier, rule: "more than one frame only when the kind is animation" },
    Scenario { id: 22, name: "frame_count_max_short_stream", source: Source::Verifier, rule: "the declared frame count is met by the stream (animation policy)" },
    Scenario { id: 23, name: "meta_count_max_short_stream", source: Source::Verifier, rule: "the declared metadata count is met by the stream (keep, all groups)" },
    Scenario { id: 24, name: "meta_under_mode_none", source: Source::Verifier, rule: "no Meta frame under metadata = none" },
    Scenario { id: 25, name: "meta_outside_mask", source: Source::Verifier, rule: "a Meta field is in the policy's field mask" },
    Scenario { id: 26, name: "meta_out_of_order", source: Source::Verifier, rule: "Meta ids strictly ascend" },
    Scenario { id: 27, name: "meta_text_rlo", source: Source::Verifier, rule: "a text is allowed (no bidi override)" },
    Scenario { id: 28, name: "meta_text_nul", source: Source::Verifier, rule: "a text is allowed (no control)" },
    Scenario { id: 29, name: "meta_text_overlong", source: Source::Verifier, rule: "a text is well-formed UTF-8 (shortest form)" },
    Scenario { id: 30, name: "meta_text_1025_bytes", source: Source::Verifier, rule: "a text is within its field's cap (CameraMake: 64 bytes)" },
    Scenario { id: 31, name: "meta_unreduced_rational", source: Source::Verifier, rule: "a rational is reduced (gcd 1)" },
    Scenario { id: 32, name: "meta_bad_calendar_date", source: Source::Verifier, rule: "a date is on the calendar (no 30 February)" },
    Scenario { id: 33, name: "no_end_status_0", source: Source::Report, rule: "a success status without End is invalid-ir" },
    Scenario { id: 34, name: "data_after_end", source: Source::Verifier, rule: "nothing follows End" },
    Scenario { id: 35, name: "endless_frames", source: Source::Verifier, rule: "no frame after the declared page" },
    Scenario { id: 36, name: "memory_bomb", source: Source::Limit, rule: "the decoder's memory is the policy's max_memory" },
    Scenario { id: 37, name: "busy_loop", source: Source::Limit, rule: "the decoder's fuel is the policy's max_fuel" },
    Scenario { id: 38, name: "ignored_refusal_then_writes", source: Source::Frame, rule: "the first refusal fixes the outcome; later writes trap" },
    Scenario { id: 39, name: "write_pointer_outside_memory", source: Source::Import, rule: "an import's pointer is inside the guest memory" },
    Scenario { id: 40, name: "read_pointer_outside_memory", source: Source::Import, rule: "an import's pointer is inside the guest memory" },
    Scenario { id: 41, name: "status_1", source: Source::Status, rule: "status 1 is malformed-input" },
    Scenario { id: 42, name: "status_2", source: Source::Status, rule: "status 2 is unsupported-input" },
    Scenario { id: 43, name: "status_3", source: Source::Status, rule: "status 3 names max_dimensions" },
    Scenario { id: 44, name: "status_4", source: Source::Status, rule: "status 4 names max_pixels" },
    Scenario { id: 45, name: "status_5", source: Source::Status, rule: "status 5 names the kind" },
    Scenario { id: 46, name: "status_6", source: Source::Status, rule: "status 6 is internal-error" },
    Scenario { id: 47, name: "status_7", source: Source::Status, rule: "status 7 names the kind" },
    Scenario { id: 48, name: "status_8", source: Source::Status, rule: "status 8 names background" },
    Scenario { id: 49, name: "status_10", source: Source::Status, rule: "status 10 is invalid-ir in 0.1.x: no honest decoder returns it" },
    Scenario { id: 50, name: "status_11", source: Source::Status, rule: "status 11 is internal-error outside the TIFF decoder" },
    Scenario { id: 51, name: "status_12", source: Source::Status, rule: "status 12 is unsupported-color" },
    Scenario { id: 52, name: "status_13", source: Source::Status, rule: "an unassigned status is internal-error" },
    Scenario { id: 53, name: "status_negative", source: Source::Status, rule: "a negative status is internal-error" },
    Scenario { id: 54, name: "success_reserved_bit_29", source: Source::Status, rule: "a success word's bits 29 to 31 are zero (a malformed status word is a decoder fault)" },
    Scenario { id: 55, name: "success_unassigned_source", source: Source::Status, rule: "a report field holds an assigned value (a malformed status word is a decoder fault)" },
    Scenario { id: 56, name: "success_mapping_contradicts_policy", source: Source::Report, rule: "the report agrees with the policy (checked after End)" },
    Scenario { id: 57, name: "success_without_end", source: Source::Report, rule: "a success status without End is invalid-ir" },
    Scenario { id: 58, name: "bad_begin_magic", source: Source::Verifier, rule: "Begin's magic is OCIR" },
    Scenario { id: 59, name: "bad_ir_version", source: Source::Verifier, rule: "the IR version is 1" },
    Scenario { id: 60, name: "bad_kind", source: Source::Verifier, rule: "the IR kind is image (1)" },
    Scenario { id: 61, name: "rows_one_byte_long", source: Source::Verifier, rule: "Rows length is exactly the derived length, not one byte more" },
    Scenario { id: 62, name: "extra_rows_after_page_before_end", source: Source::Verifier, rule: "no frame after the page's declared frames, before End" },
    Scenario { id: 63, name: "loop_count_on_still", source: Source::Verifier, rule: "a one-frame page has loop count 0" },
    Scenario { id: 64, name: "delay_on_still", source: Source::Verifier, rule: "a one-frame page has delay 0" },
    Scenario { id: 65, name: "duplicate_meta_field", source: Source::Verifier, rule: "Meta ids strictly ascend, so a field appears once" },
    Scenario { id: 66, name: "meta_count_too_few", source: Source::Verifier, rule: "the declared metadata count is delivered before the first frame" },
    Scenario { id: 67, name: "meta_count_too_many", source: Source::Verifier, rule: "exactly the declared metadata count of Meta frames" },
    Scenario { id: 68, name: "meta_count_allowed_payload_missing", source: Source::Verifier, rule: "the declared metadata count (14, the table's size) is delivered" },
    Scenario { id: 69, name: "meta_count_past_the_fields", source: Source::Verifier, rule: "at most 14 metadata fields (the closed table)" },
    Scenario { id: 70, name: "frame_count_two_payload_missing", source: Source::Verifier, rule: "the declared frame count is delivered before End (animation policy)" },
    Scenario { id: 71, name: "dropped_fifteen_unassigned", source: Source::Status, rule: "a report's dropped field of 15 is unassigned (a decoder fault)" },
    Scenario { id: 72, name: "dropped_three_on_three_field_mask", source: Source::Report, rule: "dropped plus the verified meta_count is at most the mask's field count (3 + 3 > 3)" },
    Scenario { id: 73, name: "dropped_under_mode_none", source: Source::Report, rule: "no field is dropped under metadata = none (the mask is empty)" },
    Scenario { id: 74, name: "reserved_bit_31_negative", source: Source::Status, rule: "a success word's bits 29 to 31 are zero, the sign bit included (a negative status is a decoder fault)" },
    Scenario { id: 75, name: "width_16384_lossy_webp", source: Source::Verifier, rule: "a lossy WebP page is at most 16,383 wide (the VP8 limit), so 16,384 is refused before any encoder runs" },
];

/// The scenario with `id`, or `None` for an id the table does not name.
#[must_use]
pub fn find(id: u8) -> Option<&'static Scenario> {
    SCENARIOS.iter().find(|scenario| scenario.id == id)
}
