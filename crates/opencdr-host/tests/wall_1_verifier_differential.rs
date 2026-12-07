//! WALL-1 and CVE-3: the shipped verifier module (`dist/verifier/verifier.wasm`, run by the host, a fresh instance per
//! stream) and the Rust reference verifier (`opencdr_ir::reference`) give the same verdict on every frame and at the end
//! of every stream of four classes:
//!
//! - the hand-written golden vectors and the band-geometry vectors, each with a verdict written from the spec, which both
//!   verifiers must give;
//! - the text edge streams, where **no verdict is written**: they check only that the two verifiers agree;
//! - the seeded generated streams, agreement only, with a coverage table asserted from the run.
//!
//! The comparison is by verdict only: the module's 64-byte state and the reference's typed record are different encodings
//! and are never compared. A divergence fails the test with the seed or vector name, the frame index, both verdicts and
//! the frame's head, unless it is listed in [`KNOWN_DIVERGENCES`] with its open question.

mod common;

use std::time::{Duration, Instant};

use common::{TestResult, standard_host};
use opencdr_host::{Host, Verdict, VerifierVm};
use opencdr_ir::reference::{ReferenceVerifier, State};
use opencdr_ir::vectors::bytes::{Hdr, P, begin, end, frame_start, layout, rows_of};
use opencdr_ir::vectors::{
    Expect, GROUP_FIELD_IDS, Generated, RESERVED_MASKS, Vector, band_vectors, generated,
    group_union, head_of, named, text_streams,
};
use opencdr_ir::{TAG_END, TAG_FRAME_START, TAG_HEADER, TAG_META, TAG_ROWS, split_prefix};
use opencdr_policy::MetaGroup;

/// Seeds of the seeded differential, and the streams each seed generates: `SEEDS × STREAMS_PER_SEED` streams in all.
/// Sized to run in well under 60 s in the dev profile (the measured runtime is in the implementer's report).
const SEEDS: u64 = 1_000;
const STREAMS_PER_SEED: usize = 25;

/// The deadline of one stream's instance. A stream needs milliseconds; the deadline only bounds a wedged run.
const DEADLINE: Duration = Duration::from_secs(10);

/// How many bytes of a frame a divergence report prints: the prefix and the first body bytes.
const HEAD_BYTES: usize = 24;

/// The least number of accepted seeded streams per layout, per metadata mode and per structural feature, and the least
/// number of refusals at each phase (S3). The run must reach each of them or the test fails and prints the table.
const MIN_ACCEPTED: u64 = 50;
const MIN_REFUSED: u64 = 20;

/// The refusal phases, in the order of the stream: the parameter word and `Begin` (index 0), the header, `Meta`,
/// `FrameStart`, `Rows`, `End`, and the end of the stream (`end()`). A refusal whose frame has none of these tags is `other`.
const PHASES: [&str; 7] = [
    "params/Begin",
    "header",
    "Meta",
    "FrameStart",
    "Rows",
    "End",
    "end()",
];

/// A divergence the owner has been asked about: the vector where the shipped module and the reference disagree, the
/// frame and the two verdicts observed there, and the open question. The reference must agree with the spec's verdict
/// at that vector; the module is the side that differs.
struct KnownDivergence {
    name: &'static str,
    frame: usize,
    wasm: Verdict,
    reference: Verdict,
    question: &'static str,
}

/// The open divergences. Empty while the two verifiers agree on every stream; each entry is a `kind:human` question for
/// the owner, never a weakened vector.
const KNOWN_DIVERGENCES: &[KnownDivergence] = &[];

/// The verdicts of one stream, step by step, and the end. Stops at the first refusal, as the host does, so `end` is
/// `None` when a frame refused.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Trace {
    steps: Vec<Verdict>,
    end: Option<Verdict>,
}

/// Lowercase hex of some bytes.
fn hex<'a>(bytes: impl IntoIterator<Item = &'a u8>) -> String {
    bytes
        .into_iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The shipped module's verdicts over one stream, a fresh instance under `params`. A budget ending a step is a failure
/// of the module, never a verdict to compare.
fn wasm_trace(host: &Host, params: [u8; 32], frames: &[Vec<u8>]) -> Result<Trace, String> {
    let deadline = Instant::now()
        .checked_add(DEADLINE)
        .ok_or("the test deadline overflows")?;
    let mut vm =
        VerifierVm::from_raw_params(host, params, deadline).map_err(|err| err.to_string())?;
    let mut steps = Vec::new();
    for (index, frame) in frames.iter().enumerate() {
        let verdict = vm.step(frame);
        match verdict {
            Verdict::Accepted => steps.push(verdict),
            Verdict::Refused => {
                steps.push(verdict);
                return Ok(Trace { steps, end: None });
            }
            Verdict::OutOfFuel | Verdict::Interrupted => {
                return Err(format!(
                    "frame {index}: the module's own budget ended the step: {verdict:?}"
                ));
            }
        }
    }
    let end = vm.end();
    if matches!(end, Verdict::OutOfFuel | Verdict::Interrupted) {
        return Err(format!("the module's own budget ended the end: {end:?}"));
    }
    Ok(Trace {
        steps,
        end: Some(end),
    })
}

/// The reference's verdicts over one stream, read exactly as the host reads them.
fn reference_trace(params: &[u8; 32], frames: &[Vec<u8>]) -> Trace {
    let mut state = State::start();
    let mut steps = Vec::new();
    for frame in frames {
        let len = u64::try_from(frame.len()).unwrap_or(u64::MAX);
        match ReferenceVerifier::step(params, &state, head_of(frame), len) {
            Some(next) => {
                steps.push(Verdict::Accepted);
                state = next;
            }
            None => {
                steps.push(Verdict::Refused);
                return Trace { steps, end: None };
            }
        }
    }
    let end = if ReferenceVerifier::end(params, &state) {
        Verdict::Accepted
    } else {
        Verdict::Refused
    };
    Trace {
        steps,
        end: Some(end),
    }
}

/// The verdicts a hand-written [`Expect`] names for a stream of `frames` frames.
fn expected_of(expect: Expect, frames: usize) -> Trace {
    match expect {
        Expect::Accept => Trace {
            steps: vec![Verdict::Accepted; frames],
            end: Some(Verdict::Accepted),
        },
        Expect::RefuseAtEnd => Trace {
            steps: vec![Verdict::Accepted; frames],
            end: Some(Verdict::Refused),
        },
        Expect::RefuseAtFrame(index) => {
            let mut steps = vec![Verdict::Accepted; index];
            steps.push(Verdict::Refused);
            Trace { steps, end: None }
        }
    }
}

/// The first point where the two traces disagree: the frame index (the step count for the end) and both verdicts.
fn first_divergence(shipped: &Trace, spec: &Trace) -> Option<(usize, Verdict, Verdict)> {
    for (index, (module, reference)) in shipped.steps.iter().zip(&spec.steps).enumerate() {
        if module != reference {
            return Some((index, *module, *reference));
        }
    }
    match (shipped.end, spec.end) {
        (Some(module), Some(reference)) if module != reference => {
            Some((shipped.steps.len(), module, reference))
        }
        _ => None,
    }
}

/// The report of one divergence: where, both verdicts, the parameter word and the frame's head only, never the whole
/// stream.
fn report(
    label: &str,
    params: &[u8; 32],
    frames: &[Vec<u8>],
    at: usize,
    shipped: Verdict,
    spec: Verdict,
) -> String {
    let place = if at < frames.len() {
        format!("frame {at}")
    } else {
        "the end".to_owned()
    };
    let head = frames.get(at).map_or_else(String::new, |frame| {
        hex(head_of(frame).iter().take(HEAD_BYTES))
    });
    format!(
        "{label}: divergence at {place}: the shipped module says {shipped:?}, the reference {spec:?}; params {}; frame head {head}",
        hex(params.iter())
    )
}

/// The named known divergence for `name`, if any.
fn known_for(name: &str) -> Option<&'static KnownDivergence> {
    KNOWN_DIVERGENCES.iter().find(|known| known.name == name)
}

/// Judges one hand-written vector on both verifiers, against its verdict and against each other.
fn judge_vector(host: &Host, vector: &Vector) -> Result<(), String> {
    let shipped = wasm_trace(host, vector.params, &vector.frames)?;
    let spec = reference_trace(&vector.params, &vector.frames);
    let expected = expected_of(vector.expect, vector.frames.len());
    let known = known_for(&vector.name);
    match (first_divergence(&shipped, &spec), known) {
        (None, None) if shipped == expected && spec == expected => Ok(()),
        (None, None) => Err(format!(
            "both verifiers agree with each other but not with the hand-written verdict: shipped {shipped:?}, reference {spec:?}, expected {expected:?}"
        )),
        (None, Some(known)) => Err(format!(
            "the known divergence ({}) disappeared: the two verifiers agree now",
            known.question
        )),
        (Some((at, module, reference)), None) => Err(report(
            "vector",
            &vector.params,
            &vector.frames,
            at,
            module,
            reference,
        )),
        (Some((at, module, reference)), Some(known)) => {
            if (at, module, reference) != (known.frame, known.wasm, known.reference) {
                Err(format!(
                    "the known divergence ({}) changed: now frame {at}, shipped {module:?}, reference {reference:?}",
                    known.question
                ))
            } else if spec != expected {
                Err(format!(
                    "the reference disagrees with the hand-written verdict, so the divergence is not the module's alone: reference {spec:?}, expected {expected:?}"
                ))
            } else {
                Ok(())
            }
        }
    }
}

#[test]
fn wall_1_every_golden_and_band_vector_gets_its_verdict_from_the_shipped_module_and_the_reference()
-> TestResult {
    let host = standard_host()?;
    let table: Vec<Vector> = named().into_iter().chain(band_vectors()).collect();
    let bands = table
        .iter()
        .filter(|vector| vector.name.starts_with("wall_1_band_"))
        .count();
    eprintln!("band vectors: {bands}");
    if bands < 40 {
        return Err(format!(
            "only {bands} band vectors: the boundary class is thin"
        ));
    }
    let mut failures: Vec<String> = table
        .iter()
        .filter_map(|vector| {
            judge_vector(&host, vector)
                .err()
                .map(|reason| format!("{}: {reason}", vector.name))
        })
        .collect();
    for known in KNOWN_DIVERGENCES {
        if !table.iter().any(|vector| vector.name == known.name) {
            failures.push(format!(
                "the known divergence names no vector: {}",
                known.name
            ));
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "{} of {} vectors fail the differential:\n{}",
            failures.len(),
            table.len(),
            failures.join("\n")
        ));
    }
    Ok(())
}

#[test]
fn wall_1_text_edge_streams_get_the_same_verdicts_from_the_shipped_module_and_the_reference()
-> TestResult {
    // Agreement only: no verdict is written for these streams (see `vectors::text_edges`).
    let host = standard_host()?;
    let streams = text_streams();
    let mut accepted = 0_u64;
    let mut refused = 0_u64;
    for (index, stream) in streams.iter().enumerate() {
        let shipped = wasm_trace(&host, stream.params, &stream.frames)?;
        let spec = reference_trace(&stream.params, &stream.frames);
        if let Some((at, module, reference)) = first_divergence(&shipped, &spec) {
            let label = format!("text stream {index}");
            return Err(report(
                &label,
                &stream.params,
                &stream.frames,
                at,
                module,
                reference,
            ));
        }
        if shipped.end == Some(Verdict::Accepted) {
            accepted = accepted.saturating_add(1);
        } else {
            refused = refused.saturating_add(1);
        }
    }
    eprintln!(
        "text edge streams: {} streams, {accepted} accepted, {refused} refused (agreement only)",
        streams.len()
    );
    if accepted == 0 || refused == 0 {
        return Err(format!(
            "the text class is one-sided: {accepted} accepted, {refused} refused"
        ));
    }
    Ok(())
}

/// The coverage of the seeded streams, read from the verdicts both verifiers agreed on (S3).
#[derive(Default)]
struct Coverage {
    streams: u64,
    layouts: [u64; 8],
    modes: [u64; 3],
    multi_page: u64,
    animated: u64,
    with_meta: u64,
    alpha_twin: u64,
    display_p3: u64,
    refused_at: [u64; 8],
}

impl Coverage {
    /// Counts one stream: an accepted one by its features, a refused one by the phase of its refusal.
    fn record(&mut self, stream: &Generated, spec: &Trace) {
        self.streams = self.streams.saturating_add(1);
        if spec.end == Some(Verdict::Accepted) {
            self.record_accepted(stream);
        } else {
            let phase = refusal_phase(&stream.frames, spec);
            if let Some(slot) = self.refused_at.get_mut(phase) {
                *slot = slot.saturating_add(1);
            }
        }
    }

    fn record_accepted(&mut self, stream: &Generated) {
        let flags = word_u16(&stream.params, 14).unwrap_or(0);
        let code = usize::from(flags >> 8);
        if let Some(slot) = (1..=8)
            .contains(&code)
            .then(|| self.layouts.get_mut(code.saturating_sub(1)))
            .flatten()
        {
            *slot = slot.saturating_add(1);
        }
        if let Some(slot) = self.modes.get_mut(usize::from((flags >> 1) & 3)) {
            *slot = slot.saturating_add(1);
        }
        let header = stream.frames.get(1).map_or(&[][..], Vec::as_slice);
        let header_layout = le_u16(header, 16).unwrap_or(0);
        let colour = le_u16(header, 18).unwrap_or(0);
        let frame_count = le_u32(header, 20).unwrap_or(0);
        let pages = le_u32(header, 32).unwrap_or(0);
        let with_meta = stream
            .frames
            .iter()
            .any(|frame| split_prefix(frame).is_some_and(|(tag, _)| tag == TAG_META));
        self.multi_page = self.multi_page.saturating_add(u64::from(pages > 1));
        self.animated = self.animated.saturating_add(u64::from(frame_count > 1));
        self.with_meta = self.with_meta.saturating_add(u64::from(with_meta));
        self.alpha_twin = self
            .alpha_twin
            .saturating_add(u64::from(header_layout != u16::try_from(code).unwrap_or(0)));
        self.display_p3 = self.display_p3.saturating_add(u64::from(colour == 2));
    }

    /// The rows the coverage table of the report prints.
    fn table(&self) -> String {
        let mut lines = vec![
            format!("streams {}", self.streams),
            format!("accepted per layout 1..8: {:?}", self.layouts),
            format!("accepted per mode none/keep/external: {:?}", self.modes),
            format!(
                "accepted multi-page {}, animated {}, with Meta {}, alpha twin {}, Display P3 {}",
                self.multi_page, self.animated, self.with_meta, self.alpha_twin, self.display_p3
            ),
        ];
        for (phase, count) in PHASES
            .iter()
            .copied()
            .chain(std::iter::once("other"))
            .zip(self.refused_at)
        {
            lines.push(format!("refused at {phase:<12} {count}"));
        }
        lines.join("\n")
    }

    /// Every feature and phase below its least count, one line each.
    fn shortfalls(&self) -> Vec<String> {
        let mut short = Vec::new();
        let mut check = |what: String, count: u64, least: u64| {
            if count < least {
                short.push(format!("{what}: {count} (least {least})"));
            }
        };
        for (index, count) in self.layouts.iter().enumerate() {
            check(
                format!("accepted layout {}", index.saturating_add(1)),
                *count,
                MIN_ACCEPTED,
            );
        }
        for (mode, count) in ["none", "keep", "external"].iter().zip(self.modes) {
            check(format!("accepted mode {mode}"), count, MIN_ACCEPTED);
        }
        check(
            "accepted multi-page".to_owned(),
            self.multi_page,
            MIN_ACCEPTED,
        );
        check("accepted animated".to_owned(), self.animated, MIN_ACCEPTED);
        check(
            "accepted with Meta".to_owned(),
            self.with_meta,
            MIN_ACCEPTED,
        );
        check(
            "accepted alpha twin".to_owned(),
            self.alpha_twin,
            MIN_ACCEPTED,
        );
        check(
            "accepted Display P3".to_owned(),
            self.display_p3,
            MIN_ACCEPTED,
        );
        for (phase, count) in PHASES.iter().zip(self.refused_at) {
            check(format!("refused at {phase}"), count, MIN_REFUSED);
        }
        short
    }
}

/// The phase index of a refusal: the frame it refused at, by its tag; `end()` when every frame passed and the end did
/// not; `PHASES.len()` for a frame with no phase tag.
fn refusal_phase(frames: &[Vec<u8>], spec: &Trace) -> usize {
    if spec.end.is_some() {
        return 6;
    }
    let index = spec.steps.len().saturating_sub(1);
    if index == 0 {
        return 0;
    }
    let tag = frames
        .get(index)
        .and_then(|frame| split_prefix(frame))
        .map(|(tag, _)| tag);
    match tag {
        Some(TAG_HEADER) => 1,
        Some(TAG_META) => 2,
        Some(TAG_FRAME_START) => 3,
        Some(TAG_ROWS) => 4,
        Some(TAG_END) => 5,
        _ => PHASES.len(),
    }
}

#[test]
fn wall_1_seeded_streams_get_the_same_verdict_per_frame_and_at_the_end() -> TestResult {
    let host = standard_host()?;
    let mut coverage = Coverage::default();
    for seed in 1..=SEEDS {
        for (index, stream) in generated(seed, STREAMS_PER_SEED).iter().enumerate() {
            let shipped = wasm_trace(&host, stream.params, &stream.frames)?;
            let spec = reference_trace(&stream.params, &stream.frames);
            if let Some((at, module, reference)) = first_divergence(&shipped, &spec) {
                let label = format!("seed {seed}, stream {index}");
                return Err(report(
                    &label,
                    &stream.params,
                    &stream.frames,
                    at,
                    module,
                    reference,
                ));
            }
            coverage.record(stream, &spec);
        }
    }
    eprintln!("seeded streams, coverage:\n{}", coverage.table());
    let shortfalls = coverage.shortfalls();
    if !shortfalls.is_empty() {
        return Err(format!(
            "the seeded streams do not reach every class:\n{}\n{}",
            shortfalls.join("\n"),
            coverage.table()
        ));
    }
    Ok(())
}

#[test]
fn wall_1_the_generated_streams_cover_every_metadata_mode_and_word_class() -> TestResult {
    let mut modes = [false; 3];
    let mut single_bits = [false; 14];
    let mut reserved = [false; 6];
    let mut unions = [false; 64];
    for seed in 1..=SEEDS {
        for stream in generated(seed, STREAMS_PER_SEED) {
            let flags = word_u16(&stream.params, 14).unwrap_or(0);
            if let Some(slot) = modes.get_mut(usize::from((flags >> 1) & 3)) {
                *slot = true;
            }
            let mask = word_u64(&stream.params, 24).unwrap_or(0);
            if mask.count_ones() == 1 {
                let bit = usize::try_from(mask.trailing_zeros()).unwrap_or(usize::MAX);
                if let Some(slot) = single_bits.get_mut(bit) {
                    *slot = true;
                }
            }
            for (slot, value) in reserved.iter_mut().zip(RESERVED_MASKS) {
                if mask == value {
                    *slot = true;
                }
            }
            for (choice, slot) in unions.iter_mut().enumerate() {
                if mask == group_union(choice) {
                    *slot = true;
                }
            }
        }
    }
    let coverage = [
        ("the metadata modes", modes.iter().all(|seen| *seen)),
        (
            "the single bits 0 to 13",
            single_bits.iter().all(|seen| *seen),
        ),
        ("the reserved values", reserved.iter().all(|seen| *seen)),
        (
            "the 64 unions of the groups",
            unions.iter().all(|seen| *seen),
        ),
    ];
    let absent: Vec<&str> = coverage
        .iter()
        .filter(|(_, covered)| !covered)
        .map(|(what, _)| *what)
        .collect();
    if !absent.is_empty() {
        return Err(format!("the generator never draws {}", absent.join(", ")));
    }
    Ok(())
}

#[test]
fn wall_1_the_generator_group_table_is_the_policy_table() -> TestResult {
    let groups = [
        MetaGroup::Camera,
        MetaGroup::Lens,
        MetaGroup::Author,
        MetaGroup::CaptureTime,
        MetaGroup::Exposure,
        MetaGroup::Gps,
    ];
    for (index, (group, ids)) in groups.iter().zip(GROUP_FIELD_IDS).enumerate() {
        let policy: Vec<u16> = group.fields().iter().map(|field| field.code()).collect();
        if policy != ids {
            return Err(format!(
                "group {index}: the generator's field ids {ids:?} differ from the policy's {policy:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn cve_3_a_reserved_metadata_word_is_refused_at_begin_by_both_verifiers() -> TestResult {
    let host = standard_host()?;
    // A gray 8-bit page of 2 × 1 samples: the canonical stream of the WALL-1 suite.
    let frames = vec![
        begin(),
        Hdr::still(2, 1, 3).frame(),
        frame_start(0),
        rows_of(2),
        end(),
    ];
    let accepted = Trace {
        steps: vec![Verdict::Accepted; frames.len()],
        end: Some(Verdict::Accepted),
    };
    let refused_at_begin = Trace {
        steps: vec![Verdict::Refused],
        end: None,
    };
    let clean = P::with_flags(layout(3));
    let clean_params = clean.bytes();
    let shipped = wasm_trace(&host, clean_params, &frames)?;
    if shipped != accepted || reference_trace(&clean_params, &frames) != accepted {
        return Err("the canonical gray 8-bit stream is not accepted by both verifiers".into());
    }
    for reserved in RESERVED_MASKS {
        let params = P {
            meta: reserved,
            ..clean
        }
        .bytes();
        let shipped = wasm_trace(&host, params, &frames)?;
        let spec = reference_trace(&params, &frames);
        if shipped != refused_at_begin || spec != refused_at_begin {
            return Err(format!(
                "reserved metadata word {reserved:#x}: shipped {shipped:?}, reference {spec:?}, expected a refusal at Begin"
            ));
        }
    }
    Ok(())
}

/// The `u16` word at `at` of the parameter bytes.
fn word_u16(params: &[u8; 32], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*params.get(at..)?.first_chunk::<2>()?))
}

/// The `u64` word at `at` of the parameter bytes.
fn word_u64(params: &[u8; 32], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(*params.get(at..)?.first_chunk::<8>()?))
}

/// The `u16` at `at` of a frame (its whole bytes, prefix included).
fn le_u16(frame: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*frame.get(at..)?.first_chunk::<2>()?))
}

/// The `u32` at `at` of a frame (its whole bytes, prefix included).
fn le_u32(frame: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*frame.get(at..)?.first_chunk::<4>()?))
}
