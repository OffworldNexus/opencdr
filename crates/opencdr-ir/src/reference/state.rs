//! The reference verifier's state between two frames: a typed record of where the stream stands. The shipped
//! verifier round-trips 64 bytes; the reference keeps its own record, because the differential compares verdicts,
//! not state bytes.

use crate::Layout;

/// The frame the stream expects next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    /// Nothing accepted yet: `Begin` is next.
    Begin,
    /// `Begin` accepted: the first page's `ImageHeader` is next.
    Header,
    /// A page header accepted: `Meta` (first page, while its declared count is unmet) or `FrameStart` is next.
    Lead,
    /// A `FrameStart` accepted: `Rows` is next, one per band of the current frame.
    Band,
    /// A page is complete: the next page's `ImageHeader`, or `End` once every declared page is in.
    Between,
    /// `End` accepted: nothing else may follow.
    Done,
}

/// The reference's state between two frames. [`State::start`] is the state before `Begin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub(super) phase: Phase,
    /// The layout the first header declared; every later header repeats it.
    pub(super) layout: Option<Layout>,
    /// The current page's fitted width and height.
    pub(super) width: u32,
    pub(super) height: u32,
    /// The current page's declared frame count, and the frames accepted so far on it.
    pub(super) frame_count: u32,
    pub(super) frames_done: u32,
    /// The bands accepted so far in the current frame.
    pub(super) rows_done: u32,
    /// The document's declared metadata count, and the `Meta` frames accepted so far.
    pub(super) meta_count: u32,
    pub(super) meta_done: u32,
    /// The id of the last accepted `Meta` frame (`0` before the first), for the ascending rule.
    pub(super) last_meta_field: u16,
    /// The document's declared page count, and the pages whose header is accepted.
    pub(super) page_count: u32,
    pub(super) pages_done: u32,
}

impl State {
    /// The state before the first frame.
    #[must_use]
    pub const fn start() -> Self {
        Self {
            phase: Phase::Begin,
            layout: None,
            width: 0,
            height: 0,
            frame_count: 0,
            frames_done: 0,
            rows_done: 0,
            meta_count: 0,
            meta_done: 0,
            last_meta_field: 0,
            page_count: 0,
            pages_done: 0,
        }
    }

    /// Whether `End` was accepted, so the stream is complete.
    pub(super) fn is_done(&self) -> bool {
        self.phase == Phase::Done
    }
}
