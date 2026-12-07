//! The lockstep handoff of one attempt (ADR-0001 decision 5, design §4.1). Exactly one VM runs at a time:
//! a turn token says which. The turn changes hands only at a yield (a decoder offers a frame, an encoder
//! asks for the next one, or a VM finishes) or at a close. The host thread is the scheduler and decides who
//! runs next from the yields alone, so the order of every event, the first failure and the bytes the encoder
//! reads are fixed by the data and do not depend on thread scheduling.
//!
//! The host holds one frame: the verified one, which the verifier reads (its first `min(len, 4096)` bytes
//! enter the window) and the encoder reads through the same buffer.
//!
//! A VM that ends without finishing its run (a panic in host code, or an early return) is reported to the host
//! as a host fault ([`Exit`]), so a VM thread can never leave the scheduler waiting for a turn that will not come.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::guest::Record;
use crate::host::VmUsage;
use crate::vm::TrapKind;

/// Which party holds the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    /// The host thread: the verifier, and the scheduler.
    Host,
    /// The decoder VM.
    Decoder,
    /// The encoder VM.
    Encoder,
}

/// Why a VM gave the turn back to the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Yield {
    /// The decoder offers a frame for judgement.
    Offer,
    /// The encoder needs the next frame; its read is pending.
    WantFrame,
    /// The decoder returned, trapped, or was abandoned.
    DecoderEnd,
    /// The encoder returned, trapped, or was abandoned.
    EncoderEnd,
}

/// What the host saw when it gave the turn to a VM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// The VM gave the turn back, and why.
    Yielded(Yield),
    /// The attempt's deadline passed while the VM held the turn.
    TimedOut,
    /// The link was closed.
    Closed,
}

/// How a VM ended: the host's own record first, then the runtime's verdict on the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VmEnd {
    /// The first host record of the VM, if any.
    pub(crate) record: Option<Record>,
    /// The guest's status, or the trap's kind. The trap's text is never kept.
    pub(crate) status: Result<i32, TrapKind>,
    /// What the VM used: its peak memory and the fuel it spent.
    pub(crate) usage: VmUsage,
}

/// The encoder's view of the verified frame: its bounds in the IR stream, whether End was accepted, and the
/// frame's bytes.
pub(crate) struct Window<'a> {
    /// The offset where the current frame starts.
    pub(crate) start: u64,
    /// The offset just past the current frame.
    pub(crate) end: u64,
    /// Whether the verifier has accepted End.
    pub(crate) ended: bool,
    /// The current frame's bytes, from `start`.
    pub(crate) bytes: &'a [u8],
}

/// What one attempt's encoder read, and where the verified prefix ends (testkit builds only).
#[cfg(any(test, feature = "testkit"))]
#[derive(Debug, Default)]
struct Diag {
    /// Encoder reads that copied bytes.
    encoder_reads: u64,
    /// The furthest stream byte the encoder read.
    encoder_high: u64,
    /// The end of the last frame the verifier accepted.
    accepted_end: u64,
    /// The encoder's memory high-water mark after its call: its linear memory's size, which only grows.
    encoder_memory: u64,
}

/// The state every party reads and writes under the lock.
struct State {
    turn: Turn,
    closed: bool,
    yielded: Option<Yield>,
    offered: Option<Vec<u8>>,
    accepted: bool,
    frame: Vec<u8>,
    frame_start: u64,
    frame_end: u64,
    ended: bool,
    /// What the encoder read and the verified prefix: the testkit's diagnostics of one attempt.
    #[cfg(any(test, feature = "testkit"))]
    diag: Diag,
    decoder_end: Option<VmEnd>,
    encoder_end: Option<VmEnd>,
    output: Vec<u8>,
    /// The attempt's usage per VM. Kept in every build; only the testkit accessor reads it.
    #[cfg_attr(
        not(any(test, feature = "testkit")),
        allow(dead_code, reason = "read only by the testkit accessors")
    )]
    decoder_usage: VmUsage,
    #[cfg_attr(
        not(any(test, feature = "testkit")),
        allow(dead_code, reason = "read only by the testkit accessors")
    )]
    verifier_usage: VmUsage,
    #[cfg_attr(
        not(any(test, feature = "testkit")),
        allow(dead_code, reason = "read only by the testkit accessors")
    )]
    encoder_usage: VmUsage,
}

/// The lockstep handoff. One is made per attempt, and shared by the host and both VM threads.
pub(crate) struct Link {
    state: Mutex<State>,
    turn_changed: Condvar,
}

impl Default for Link {
    fn default() -> Self {
        Self::new()
    }
}

impl Link {
    /// A fresh link: the host holds the turn, nothing is offered and no frame is accepted.
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(State {
                turn: Turn::Host,
                closed: false,
                yielded: None,
                offered: None,
                accepted: false,
                frame: Vec::new(),
                frame_start: 0,
                frame_end: 0,
                ended: false,
                #[cfg(any(test, feature = "testkit"))]
                diag: Diag::default(),
                decoder_end: None,
                encoder_end: None,
                output: Vec::new(),
                decoder_usage: VmUsage::default(),
                verifier_usage: VmUsage::default(),
                encoder_usage: VmUsage::default(),
            }),
            turn_changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, guard: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.turn_changed
            .wait(guard)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// VM side: waits until the host gives `me` the turn or the link closes. Returns `true` when closed.
    pub(crate) fn await_turn(&self, me: Turn) -> bool {
        let mut state = self.lock();
        while state.turn != me && !state.closed {
            state = self.wait(state);
        }
        state.closed
    }

    /// VM side: gives the turn to the host with `yielded`, and waits until the host gives it back. Returns `true`
    /// when the link closed instead.
    pub(crate) fn hand_over(&self, me: Turn, yielded: Yield) -> bool {
        let mut state = self.lock();
        state.yielded = Some(yielded);
        state.turn = Turn::Host;
        self.turn_changed.notify_all();
        while state.turn != me && !state.closed {
            state = self.wait(state);
        }
        state.closed
    }

    /// VM side, last: stores the VM's end (and an encoder's output), and gives the turn to the host without
    /// waiting.
    pub(crate) fn finish(&self, me: Turn, end: VmEnd, output: Vec<u8>) {
        let mut state = self.lock();
        let usage = end.usage;
        let yielded = match me {
            Turn::Encoder => {
                state.encoder_usage = usage;
                state.encoder_end = Some(end);
                state.output = output;
                Yield::EncoderEnd
            }
            Turn::Decoder | Turn::Host => {
                state.decoder_usage = usage;
                state.decoder_end = Some(end);
                Yield::DecoderEnd
            }
        };
        state.yielded = Some(yielded);
        state.turn = Turn::Host;
        self.turn_changed.notify_all();
    }

    /// Gives the host a VM's end that the VM did not produce itself: the VM ended without finishing its run. The
    /// end is a host fault, so the outcome is `internal-error`, and the host never waits for a turn that will not
    /// come.
    fn abandon(&self, me: Turn) {
        let host_fault = VmEnd {
            record: None,
            status: Err(TrapKind::Host),
            usage: VmUsage::default(),
        };
        let mut state = self.lock();
        let yielded = match me {
            Turn::Encoder => {
                state.encoder_end = Some(host_fault);
                Yield::EncoderEnd
            }
            Turn::Decoder | Turn::Host => {
                state.decoder_end = Some(host_fault);
                Yield::DecoderEnd
            }
        };
        state.yielded = Some(yielded);
        state.turn = Turn::Host;
        self.turn_changed.notify_all();
    }

    /// Decoder side: offers a frame to the host and waits until the encoder has consumed it and the turn comes
    /// back. Returns `true` only when the host accepted the frame.
    pub(crate) fn offer(&self, frame: Vec<u8>) -> bool {
        {
            let mut state = self.lock();
            state.offered = Some(frame);
            state.accepted = false;
        }
        let closed = self.hand_over(Turn::Decoder, Yield::Offer);
        !closed && self.lock().accepted
    }

    /// Encoder side: asks for the next frame and waits for it. Returns `true` when the link closed.
    pub(crate) fn wait_for_frame(&self) -> bool {
        self.hand_over(Turn::Encoder, Yield::WantFrame)
    }

    /// Encoder side: runs `f` on the current window, under the lock. `f` must not reach the link.
    pub(crate) fn with_window<R>(&self, f: impl FnOnce(Window<'_>) -> R) -> R {
        let state = self.lock();
        f(Window {
            start: state.frame_start,
            end: state.frame_end,
            ended: state.ended,
            bytes: &state.frame,
        })
    }

    /// Encoder side: records the encoder's memory size after its call (testkit builds only).
    #[cfg(any(test, feature = "testkit"))]
    pub(crate) fn note_memory(&self, bytes: u64) {
        self.lock().diag.encoder_memory = bytes;
    }

    /// The encoder's memory high-water mark, once it has run (testkit builds only).
    #[cfg(any(test, feature = "testkit"))]
    pub(crate) fn encoder_memory(&self) -> u64 {
        self.lock().diag.encoder_memory
    }

    /// Encoder side: records one read that copied bytes, which ended at `end` (testkit builds only).
    #[cfg(any(test, feature = "testkit"))]
    pub(crate) fn note_read(&self, end: u64) {
        let mut state = self.lock();
        state.diag.encoder_reads = state.diag.encoder_reads.saturating_add(1);
        state.diag.encoder_high = state.diag.encoder_high.max(end);
    }

    /// Host side: gives the turn to `vm` and waits until it gives the turn back, bounded by `deadline`.
    pub(crate) fn run(&self, vm: Turn, deadline: Instant) -> Event {
        let mut state = self.lock();
        if state.closed {
            return Event::Closed;
        }
        state.turn = vm;
        self.turn_changed.notify_all();
        loop {
            if state.closed {
                return Event::Closed;
            }
            if state.turn == Turn::Host {
                return match state.yielded.take() {
                    Some(yielded) => Event::Yielded(yielded),
                    None => Event::Closed,
                };
            }
            let now = Instant::now();
            if now >= deadline {
                return Event::TimedOut;
            }
            let (guard, _) = self
                .turn_changed
                .wait_timeout(state, deadline.saturating_duration_since(now))
                .unwrap_or_else(PoisonError::into_inner);
            state = guard;
        }
    }

    /// Host side: takes the frame the decoder offered.
    pub(crate) fn take_offer(&self) -> Vec<u8> {
        self.lock().offered.take().unwrap_or_default()
    }

    /// Host side: whether the verifier has accepted End.
    pub(crate) fn ended(&self) -> bool {
        self.lock().ended
    }

    /// Host side: accepts the offered frame as the current window. The previous frame is dropped here, so one
    /// frame is resident at a time.
    pub(crate) fn accept(&self, frame: Vec<u8>, is_end: bool) {
        let mut state = self.lock();
        let len = u64::try_from(frame.len()).unwrap_or(u64::MAX);
        state.frame_start = state.frame_end;
        state.frame_end = state.frame_end.saturating_add(len);
        state.frame = frame;
        state.ended |= is_end;
        state.accepted = true;
        #[cfg(any(test, feature = "testkit"))]
        {
            state.diag.accepted_end = state.frame_end;
        }
    }

    /// Host side: closes the link. Every VM waiting for the turn wakes and stops, and every later import refuses
    /// without a record.
    pub(crate) fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        self.turn_changed.notify_all();
    }

    /// Host side: the decoder's end, once it has finished.
    pub(crate) fn take_decoder_end(&self) -> Option<VmEnd> {
        self.lock().decoder_end.take()
    }

    /// Host side: the encoder's end, once it has finished.
    pub(crate) fn take_encoder_end(&self) -> Option<VmEnd> {
        self.lock().encoder_end.take()
    }

    /// Host side: the encoder's output, once it has finished.
    pub(crate) fn take_output(&self) -> Vec<u8> {
        std::mem::take(&mut self.lock().output)
    }

    /// Host side: records the verifier's usage once the attempt is over. The verifier is not a VM of the handoff, so
    /// it reports here rather than through a [`VmEnd`].
    pub(crate) fn note_verifier(&self, usage: VmUsage) {
        self.lock().verifier_usage = usage;
    }

    /// The furthest byte of the IR stream the encoder has read (test builds only).
    #[cfg(test)]
    pub(crate) fn encoder_high_water(&self) -> u64 {
        self.lock().diag.encoder_high
    }

    /// What the attempt's encoder read and where its verified prefix ends (test and testkit builds only).
    #[cfg(any(test, feature = "testkit"))]
    pub(crate) fn diagnostics(&self) -> crate::RunDiagnostics {
        let state = self.lock();
        crate::RunDiagnostics {
            encoder_reads: state.diag.encoder_reads,
            encoder_high_water: state.diag.encoder_high,
            verified_end: state.diag.accepted_end,
            decoder: state.decoder_usage,
            verifier: state.verifier_usage,
            encoder: state.encoder_usage,
        }
    }
}

/// The exit of one VM's run, held by its thread. Finishing the run disarms it; any other exit (a panic, or a
/// return before the run) reports the VM as a host fault to the scheduler, so the scheduler never waits for a
/// turn that will not come (ADR-0001 decision 5, the close rule).
pub(crate) struct Exit<'a> {
    link: &'a Link,
    turn: Turn,
    finished: bool,
}

impl<'a> Exit<'a> {
    /// The exit guard of the VM `turn`.
    pub(crate) fn new(link: &'a Link, turn: Turn) -> Self {
        Self {
            link,
            turn,
            finished: false,
        }
    }

    /// Marks the run as finished normally: the VM has already handed its end to the host.
    pub(crate) fn finished(&mut self) {
        self.finished = true;
    }
}

impl Drop for Exit<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.link.abandon(self.turn);
        }
    }
}

/// The attempt's closing guard: closes the link when the scheduler exits by any path, including a panic, so the
/// VM threads wake and stop before the scope joins them.
pub(crate) struct CloseOnExit<'a>(pub(crate) &'a Link);

impl Drop for CloseOnExit<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests;
