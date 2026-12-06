//! The hostile test decoder (ADR-0001 decision 4, ADR-0002 decision 1, WALL-1 and WALL-2): one real wasm module that plays
//! a compromised PNG decoder. Its behaviour is selected by the scenario byte, the input's byte 8 after the eight-byte PNG
//! signature, so one module covers every scenario and the host feeds the scenario as the document. Every scenario is
//! expected to end as a typed rejection, and never to reach the encoder beyond the verified prefix, except the honest
//! control (scenario 0), which must end `Disarmed` beside every hostile path.
//!
//! This crate is a test artefact. It lives under `tests/guests`, outside the shipped `crates/*`, and no shipped build
//! links it. Only the scenario byte and the host's two imports are touched: `read` (the scenario byte, and nothing else),
//! `write` (every frame) and, for two scenarios, a raw call with a pointer the module could not have. The honest control
//! is written by the canonical IR writer; every other frame is built byte by byte (`frames`), because a hostile decoder
//! writes what no canonical writer would.
//!
//! # Scenario table
//!
//! The ids, names, sources and the rule each violates are the [`SCENARIOS`] constant. The host test
//! `wall_1_the_hostile_decoder_table` maps each id to its policy and asserts its exact code and key. The sources:
//! `verifier` (the verifier refuses: `invalid-ir`), `frame` (the host's frame-size gate: `invalid-ir`), `import` (a raw
//! call refused: `malformed-input`), `limit` (a host record: `memory-exceeded` or `fuel-exceeded`), `status` (the
//! decoder's status word, mapped by the status table), `report` (the success word, checked by the host), `honest`.
//!
//! | Id | Name | Source | Rule violated |
//! |---|---|---|---|
//! | 0 | `honest` | honest | a canonical 2 × 2 page of the policy's layout is disarmed |
//! | 1–4 | `rows_before_header`, `frame_start_before_header`, `second_begin`, `end_twice` | verifier | the frame order of IR v1 |
//! | 5–7 | `unknown_tag`, `wrong_body_len`, `trailing_bytes_in_frame` | verifier | tags, lengths and fixed-width bodies |
//! | 8–12 | `truncated_header`, `frame_under_eight_bytes`, `frame_over_band`, `rows_length_not_derived`, `missing_rows` | verifier, frame | a whole frame, the frame size, the derived `Rows` length, the page's rows |
//! | 13–15 | `width_zero`, `width_65536`, `pixels_over_max_pixels` | verifier | a side is 1 to 65 535; `width × height` within `max_pixels` |
//! | 16–19 | `layout_not_the_policys`, `alpha_twin_without_flag`, `colour_not_the_policys`, `colour_reserved` | verifier | the policy's layout and colour; reserved colour codes |
//! | 20–23 | `pages_without_flag`, `frames_without_animation`, `frame_count_max_short_stream`, `meta_count_max_short_stream` | verifier | pages and frames only for their kind; declared counts are met |
//! | 24–32 | `meta_under_mode_none`, `meta_outside_mask`, `meta_out_of_order`, `meta_text_rlo`, `meta_text_nul`, `meta_text_overlong`, `meta_text_1025_bytes`, `meta_unreduced_rational`, `meta_bad_calendar_date` | verifier | the mode, the mask, the order, the text, the rational and the calendar rules |
//! | 33–35 | `no_end_status_0`, `data_after_end`, `endless_frames` | report, verifier | a success without `End`; nothing after `End`; no frame after the page |
//! | 36–37 | `memory_bomb`, `busy_loop` | limit | the policy's `max_memory` and `max_fuel` |
//! | 38–40 | `ignored_refusal_then_writes`, `write_pointer_outside_memory`, `read_pointer_outside_memory` | frame, import | the first refusal fixes the outcome; an import's pointer is in memory |
//! | 41–53 | `status_1` … `status_13`, `status_negative` | status | the closed decoder status set |
//! | 54–57 | `success_reserved_bit_29`, `success_unassigned_source`, `success_mapping_contradicts_policy`, `success_without_end` | status (54–55), report (56–57) | the success word's bits and fields (a decoder fault: `internal-error`); the report against the policy, `End` |
//! | 71–74 | `dropped_fifteen_unassigned`, `dropped_three_on_three_field_mask`, `dropped_under_mode_none`, `reserved_bit_31_negative` | status (71, 74), report (72–73) | `dropped` 15 is unassigned; `dropped` plus the verified `meta_count` above the mask's field count (any drop under `none`); the sign bit and bits 29 to 31 are zero |
//! | 58–60 | `bad_begin_magic`, `bad_ir_version`, `bad_kind` | verifier | `Begin`'s magic, version and kind |
//! | 61–64 | `rows_one_byte_long`, `extra_rows_after_page_before_end`, `loop_count_on_still`, `delay_on_still` | verifier | the derived `Rows` length; one page of rows; a still's loop and delay are 0 |
//! | 65–69 | `duplicate_meta_field`, `meta_count_too_few`, `meta_count_too_many`, `meta_count_allowed_payload_missing`, `meta_count_past_the_fields` | verifier | metadata ids ascend; the declared metadata count is exact; at most 14 fields |
//! | 70 | `frame_count_two_payload_missing` | verifier | the declared frame count is delivered before `End` on an animation page |
//!
//! The policy each scenario runs under is the host test's, chosen so that the scenario's own rule is the one that refuses:
//! metadata scenarios keep metadata for the group they name; the count scenarios run under the policy that admits the
//! count's kind.

#![deny(unsafe_code)]
#![warn(missing_docs)]
// The hostile decoder is a test artefact, not a shipped decoder: its scenarios allocate and index their own fixed frame
// sizes, and an overflow there is a bug in the scenario. The shipped decoders keep every lint of the workspace.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the hostile decoder builds its own fixed frames; the test asserts what the host does with them"
)]

#[cfg(target_arch = "wasm32")]
mod entry;
pub mod frames;
pub mod scenario;

pub use scenario::{Raw, SCENARIOS, Scenario, Source, find, play};

/// The offset of the scenario byte in the input: after the eight-byte PNG signature.
pub const SCENARIO_AT: u64 = 8;

/// The identity the hostile module is pinned under, for the tests' pin tables. A test artefact: no hash table of a
/// shipped host ever names it.
pub const PIN: (&str, &str) = ("opencdr-hostile", env!("CARGO_PKG_VERSION"));
