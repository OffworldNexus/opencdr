//! The pipeline's imports (design §4.2, ADR-0001 decisions 4 and 5): the decoder's checked `write`, which
//! hands one frame to the lockstep handoff, and the encoder's `read` over the verified window and its
//! `write`, which appends the output. Every refusal goes through the same steps as the other checked
//! imports (`import`): ranges, then the role's caps, then the fuel debit, then one copy.

use std::sync::Arc;

use opencdr_ir::BAND_BYTES;
use wasmtime::{Caller, Linker, Memory};

use crate::guest::{Guest, Pipe, Refusal};
use crate::import::{
    self, check_poisoned, debit, memory_len, memory_of, poison_quietly, refuse, trap,
};
use crate::link::{Link, Window};

/// The smallest frame: the eight-byte prefix of `tag` and `body_len`.
const FRAME_PREFIX_BYTES: u64 = 8;
/// The largest frame the decoder may write: `8 + BAND_BYTES` (ADR-0002, ADR-0003).
pub(crate) const MAX_FRAME_BYTES: u64 = FRAME_PREFIX_BYTES + BAND_BYTES;

/// Links the decoder's imports: the input `read` and the frame `write`.
pub(crate) fn link_decoder(linker: &mut Linker<Guest>) -> wasmtime::Result<()> {
    import::link(linker)?;
    linker.func_wrap(
        "opencdr",
        "write",
        |caller: Caller<'_, Guest>, ptr: i64, len: i64| decoder_write(caller, ptr, len),
    )?;
    Ok(())
}

/// Links the encoder's imports: the verified-window `read` and the output `write`.
pub(crate) fn link_encoder(linker: &mut Linker<Guest>) -> wasmtime::Result<()> {
    linker.func_wrap(
        "opencdr",
        "read",
        |caller: Caller<'_, Guest>, offset: i64, ptr: i64, len: i64| {
            encoder_read(caller, offset, ptr, len)
        },
    )?;
    linker.func_wrap(
        "opencdr",
        "write",
        |caller: Caller<'_, Guest>, ptr: i64, len: i64| encoder_write(caller, ptr, len),
    )?;
    Ok(())
}

/// The decoder's `write`: one complete frame per call (design §4.2). The frame is checked, copied once into
/// the host's frame buffer and offered to the lockstep handoff. It returns `len` only when the verifier
/// accepted the frame and the encoder has consumed it; otherwise `-1`, with the instance poisoned.
fn decoder_write(mut caller: Caller<'_, Guest>, ptr: i64, len: i64) -> wasmtime::Result<i64> {
    let (ptr, len) = (ptr.cast_unsigned(), len.cast_unsigned());
    check_poisoned(&caller)?;
    let memory = memory_of(&mut caller)?;
    let memory_end = memory_len(&caller, memory);

    // Step 1: the guest's range, checked in u64 against this call's memory length.
    let Some(end) = ptr.checked_add(len) else {
        return refuse(&mut caller, Refusal::Range);
    };
    if end > memory_end {
        return refuse(&mut caller, Refusal::Range);
    }
    // Step 2: the frame's caps, before anything is allocated or copied.
    if !(FRAME_PREFIX_BYTES..=MAX_FRAME_BYTES).contains(&len) {
        return refuse(&mut caller, Refusal::FrameSize);
    }
    let (link, ir_bytes, max_ir_bytes) = match &caller.data().pipe {
        Pipe::Decoder(side) => (Arc::clone(&side.link), side.ir_bytes, side.max_ir_bytes),
        _ => return Err(trap("the write belongs to a decoder")),
    };
    let Some(total) = ir_bytes
        .checked_add(len)
        .filter(|total| *total <= max_ir_bytes)
    else {
        return refuse(&mut caller, Refusal::IrBytes);
    };

    // Step 3: the fuel debit, before the copy.
    debit(&mut caller, len)?;

    // Step 4: one copy, from the decoder's memory into the host's frame buffer. The buffer is sized after
    // the cap, so its allocation is bounded by a constant.
    let frame_len = usize::try_from(len).map_err(|_| trap("the frame length is out of range"))?;
    let source = usize::try_from(ptr).map_err(|_| trap("the frame pointer is out of range"))?;
    let mut frame = Vec::new();
    frame
        .try_reserve_exact(frame_len)
        .map_err(|_| trap("the host frame could not be allocated"))?;
    frame.resize(frame_len, 0);
    memory
        .read(&caller, source, &mut frame)
        .map_err(|_| trap("guest memory read failed"))?;
    if let Pipe::Decoder(side) = &mut caller.data_mut().pipe {
        side.ir_bytes = total;
    }

    // The lockstep handoff: the verifier and the encoder judge and consume the frame before this returns.
    if link.offer(frame) {
        Ok(i64::try_from(len).unwrap_or(i64::MAX))
    } else {
        poison_quietly(&mut caller)
    }
}

/// What one encoder read decided under the window's lock.
enum Step {
    /// The read is answered with this count (or refused with `-1`).
    Done(i64),
    /// The read is at the end of the current frame and no next frame is accepted yet.
    Wait,
}

/// The encoder's `read`: the verified IR stream by absolute offset (design §4.2, "Encoder read window").
/// The current frame is `[start, end)`. An offset below `start` (no rewind) or above `end` is refused. An
/// offset at `end` waits for the next accepted frame, or returns `0` once End is accepted. Otherwise the
/// read is clipped at `end`.
fn encoder_read(
    mut caller: Caller<'_, Guest>,
    offset: i64,
    ptr: i64,
    len: i64,
) -> wasmtime::Result<i64> {
    let (offset, ptr, len) = (
        offset.cast_unsigned(),
        ptr.cast_unsigned(),
        len.cast_unsigned(),
    );
    check_poisoned(&caller)?;
    let memory = memory_of(&mut caller)?;
    let memory_end = memory_len(&caller, memory);
    let Some(end) = ptr.checked_add(len) else {
        return refuse(&mut caller, Refusal::Range);
    };
    if end > memory_end {
        return refuse(&mut caller, Refusal::Range);
    }
    let link = match &caller.data().pipe {
        Pipe::Encoder(side) => Arc::clone(&side.link),
        _ => return Err(trap("the read belongs to an encoder")),
    };
    loop {
        let (step, _high) = answer_read(&link, &mut caller, memory, (offset, ptr, len))?;
        #[cfg(any(test, feature = "testkit"))]
        if let Some(high) = _high {
            link.note_read(high);
        }
        match step {
            Step::Done(count) => return Ok(count),
            Step::Wait => {
                if link.wait_for_frame() {
                    return Err(trap("the handoff closed while the encoder waited"));
                }
            }
        }
    }
}

/// Answers one encoder read against the current window. Returns the step and, when bytes were copied, the
/// offset just past them.
fn answer_read(
    link: &Link,
    caller: &mut Caller<'_, Guest>,
    memory: Memory,
    (offset, ptr, len): (u64, u64, u64),
) -> wasmtime::Result<(Step, Option<u64>)> {
    link.with_window(|window| read_window(caller, memory, &window, (offset, ptr, len)))
}

/// The window's decision for one read, under the lock: a refusal, the end of a stream, a wait, or the copy.
fn read_window(
    caller: &mut Caller<'_, Guest>,
    memory: Memory,
    window: &Window<'_>,
    (offset, ptr, len): (u64, u64, u64),
) -> wasmtime::Result<(Step, Option<u64>)> {
    if offset < window.start || offset > window.end {
        return Ok((Step::Done(refuse(caller, Refusal::EncoderWindow)?), None));
    }
    if offset == window.end {
        if window.ended {
            debit(caller, 0)?;
            return Ok((Step::Done(0), None));
        }
        return Ok((Step::Wait, None));
    }
    let available = window.end.saturating_sub(offset);
    let moved = len.min(available);
    debit(caller, moved)?;
    let from = usize::try_from(offset.saturating_sub(window.start))
        .map_err(|_| trap("the window offset is out of range"))?;
    let count = usize::try_from(moved).map_err(|_| trap("the read length is out of range"))?;
    let to = from
        .checked_add(count)
        .ok_or_else(|| trap("the read length is out of range"))?;
    let chunk = window
        .bytes
        .get(from..to)
        .ok_or_else(|| trap("the window does not hold the read"))?;
    let dest = usize::try_from(ptr).map_err(|_| trap("pointer out of range"))?;
    memory
        .write(&mut *caller, dest, chunk)
        .map_err(|_| trap("guest memory write failed"))?;
    let high = offset.saturating_add(moved);
    Ok((
        Step::Done(i64::try_from(moved).unwrap_or(i64::MAX)),
        Some(high),
    ))
}

/// The encoder's `write`: appends the bytes at `ptr` to the output, within `max_output_bytes` (design §4.2).
fn encoder_write(mut caller: Caller<'_, Guest>, ptr: i64, len: i64) -> wasmtime::Result<i64> {
    let (ptr, len) = (ptr.cast_unsigned(), len.cast_unsigned());
    check_poisoned(&caller)?;
    let memory = memory_of(&mut caller)?;
    let memory_end = memory_len(&caller, memory);
    let Some(end) = ptr.checked_add(len) else {
        return refuse(&mut caller, Refusal::Range);
    };
    if end > memory_end {
        return refuse(&mut caller, Refusal::Range);
    }
    let (produced, max_output_bytes) = match &caller.data().pipe {
        Pipe::Encoder(side) => (
            u64::try_from(side.output.len()).unwrap_or(u64::MAX),
            side.max_output_bytes,
        ),
        _ => return Err(trap("the write belongs to an encoder")),
    };
    if produced
        .checked_add(len)
        .is_none_or(|total| total > max_output_bytes)
    {
        return refuse(&mut caller, Refusal::OutputBytes);
    }
    debit(&mut caller, len)?;

    // The output is taken out of the store while the bytes are read, so the copy writes straight into it.
    let mut output = match &mut caller.data_mut().pipe {
        Pipe::Encoder(side) => std::mem::take(&mut side.output),
        _ => return Err(trap("the write belongs to an encoder")),
    };
    let frame_len = usize::try_from(len).map_err(|_| trap("the write length is out of range"))?;
    let start = output.len();
    let stop = start
        .checked_add(frame_len)
        .ok_or_else(|| trap("the write length is out of range"))?;
    let source = usize::try_from(ptr).map_err(|_| trap("pointer out of range"))?;
    output
        .try_reserve(frame_len)
        .map_err(|_| trap("the output could not be allocated"))?;
    output.resize(stop, 0);
    let copied = output
        .get_mut(start..stop)
        .ok_or_else(|| trap("the output is short"));
    let result = match copied {
        Ok(slice) => memory
            .read(&caller, source, slice)
            .map_err(|_| trap("guest memory read failed")),
        Err(err) => Err(err),
    };
    if let Pipe::Encoder(side) = &mut caller.data_mut().pipe {
        side.output = output;
    }
    result?;
    Ok(i64::try_from(len).unwrap_or(i64::MAX))
}
