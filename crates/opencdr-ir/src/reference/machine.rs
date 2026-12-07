//! The stream's grammar as a phase machine (`Spec.lean`'s `serialise` and `docOk`, images-ir §4.4 and §4.6): which
//! frame may come next, and the counts each page and the document declare. Each transition returns the next
//! state or `None`; nothing here mutates its input.

use crate::{
    Frame, Geometry, ImageHeader, Layout, MAX_DELAY_MS, META_FIELD_COUNT, MetaEntry, MetaMode,
    VerifierFlags,
};

use super::meta;
use super::params::RefParams;
use super::state::{Phase, State};

/// The largest loop count of an animated page (`MAX_LOOP`).
const MAX_LOOP: u32 = 65_535;

/// A control frame (every frame but `Rows`), decoded whole by the wire owner and read against the phase.
pub(super) fn control(params: &RefParams, state: &State, frame: &Frame<'_>) -> Option<State> {
    match (state.phase, frame) {
        (Phase::Begin, Frame::Begin) => Some(State {
            phase: Phase::Header,
            ..*state
        }),
        (Phase::Header, Frame::Header(header)) => header_frame(params, state, *header, true),
        (Phase::Between, Frame::Header(header)) => header_frame(params, state, *header, false),
        (Phase::Lead, Frame::Meta(entry)) => meta_frame(params, state, entry),
        (Phase::Lead, Frame::FrameStart { delay_ms }) => frame_start(state, *delay_ms),
        (Phase::Between, Frame::End) => finish(state),
        _ => None,
    }
}

/// A `Rows` frame: its body must be exactly the band the page's geometry derives for the current band.
pub(super) fn rows(state: &State, body_len: u32) -> Option<State> {
    if state.phase != Phase::Band {
        return None;
    }
    let geometry = Geometry::new(state.width, state.height, state.layout?).ok()?;
    if geometry.band_len(u64::from(state.rows_done))? != u64::from(body_len) {
        return None;
    }
    let rows_done = state.rows_done.checked_add(1)?;
    if u64::from(rows_done) < geometry.band_count() {
        return Some(State {
            rows_done,
            ..*state
        });
    }
    let frames_done = state.frames_done.checked_add(1)?;
    Some(State {
        phase: if frames_done == state.frame_count {
            Phase::Between
        } else {
            Phase::Lead
        },
        rows_done: 0,
        frames_done,
        ..*state
    })
}

/// An `ImageHeader`: the first one of the document (`first`) fixes the document's counts and layout, a later one
/// repeats the layout and declares no count. Every page's geometry, colour and frame rules are checked here.
fn header_frame(
    params: &RefParams,
    state: &State,
    header: ImageHeader,
    first: bool,
) -> Option<State> {
    let flags = params.flags();
    if first {
        if !layout_admitted(flags, header.layout) {
            return None;
        }
    } else if state.layout != Some(header.layout) || state.pages_done >= state.page_count {
        return None;
    }
    if header.color_space != params.color_space()
        || !(1..=params.max_width()).contains(&header.width)
        || !(1..=params.max_height()).contains(&header.height)
    {
        return None;
    }
    let pixels = u64::from(header.width).checked_mul(u64::from(header.height))?;
    if pixels > params.max_pixels() || !frame_counts_ok(flags, header) {
        return None;
    }
    let mut next = State {
        phase: Phase::Lead,
        layout: Some(header.layout),
        width: header.width,
        height: header.height,
        frame_count: header.frame_count,
        frames_done: 0,
        rows_done: 0,
        pages_done: state.pages_done.checked_add(1)?,
        ..*state
    };
    if first {
        if header.page_count == 0 || (header.page_count > 1 && !flags.pages()) {
            return None;
        }
        if header.meta_count > u32::try_from(META_FIELD_COUNT).unwrap_or(0)
            || (flags.metadata() == MetaMode::None && header.meta_count != 0)
        {
            return None;
        }
        next.page_count = header.page_count;
        next.meta_count = header.meta_count;
    } else if header.page_count != 0 || header.meta_count != 0 {
        return None;
    }
    Some(next)
}

/// The layout of a header: the params' layout, or its alpha twin (code + 1) when the flags accept one.
fn layout_admitted(flags: VerifierFlags, layout: Layout) -> bool {
    let own = flags.layout();
    layout == own || (flags.alpha_optional() && own.code().checked_add(1) == Some(layout.code()))
}

/// The frame count of a page and the loop count of its animation: one frame needs no animation and loops
/// zero times, more frames need the animation flag and a loop count of at most `MAX_LOOP`.
fn frame_counts_ok(flags: VerifierFlags, header: ImageHeader) -> bool {
    if header.frame_count == 0 {
        return false;
    }
    if header.frame_count == 1 {
        header.loop_count == 0
    } else {
        flags.animation() && header.loop_count <= MAX_LOOP
    }
}

/// A `Meta` frame: only in the first page's lead, and only the declared count of them, in strictly ascending
/// field order, each field the mask admits, each value within its rule.
fn meta_frame(params: &RefParams, state: &State, entry: &MetaEntry) -> Option<State> {
    if state.meta_done >= state.meta_count || state.frames_done != 0 {
        return None;
    }
    if !params.meta_fields().contains(entry.field()) {
        return None;
    }
    let id = entry.field().code();
    if id <= state.last_meta_field || !meta::value_ok(entry) {
        return None;
    }
    Some(State {
        meta_done: state.meta_done.checked_add(1)?,
        last_meta_field: id,
        ..*state
    })
}

/// A `FrameStart`: every declared metadata frame is in; a still frame has delay `0`, an animated frame at most
/// `MAX_DELAY_MS`.
fn frame_start(state: &State, delay_ms: u32) -> Option<State> {
    if state.meta_done != state.meta_count {
        return None;
    }
    let delay_ok = if state.frame_count == 1 {
        delay_ms == 0
    } else {
        delay_ms <= MAX_DELAY_MS
    };
    if !delay_ok {
        return None;
    }
    Some(State {
        phase: Phase::Band,
        rows_done: 0,
        ..*state
    })
}

/// `End`: only once every declared page is in, and only then is the stream complete.
fn finish(state: &State) -> Option<State> {
    if state.pages_done == 0 || state.pages_done != state.page_count {
        return None;
    }
    Some(State {
        phase: Phase::Done,
        ..*state
    })
}
