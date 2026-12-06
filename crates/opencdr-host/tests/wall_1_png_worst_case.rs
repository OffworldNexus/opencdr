//! WALL-1 and IMG-13 (the encoder's worst buffers stay bounded): the real encoder module on the widest page the IR
//! admits in its deepest layout. A 65,535 x 3 RGBA16 animation of two frames makes every band one row of 524,280
//! bytes, the largest a frame can hold. The test runs it through `Host::disarm` (the real identify, verifier and
//! encoder, with a decoder that replays the frames) and checks that the output is the page; then it runs the same
//! module directly under wasmtime and reads its memory, which must stay under 4 MiB.

// Test code: the frame offsets are sums of lengths the test has just measured.
#![allow(clippy::arithmetic_side_effects)]

mod common;

use std::time::Duration;

use common::{TestResult, identify_bytes, import_fuel, png_head, verifier_bytes, wat};
use opencdr_host::{EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource};
use opencdr_ir::{AnimFrame, Layout};
use opencdr_policy::{BitDepth, Channels, Format, Kind, Policy};
use opencdr_testkit::ir_gen;

const WIDTH: u32 = 65_535;
const HEIGHT: u32 = 3;
const FRAMES: usize = 2;
/// The memory the encoder may reach at its worst: a band, three row buffers, the zlib state and the chunk pieces come
/// to about 2.6 MiB; the ceiling leaves room for the allocator and the stack.
const MEMORY_CEILING: u64 = 4 * 1024 * 1024;
/// One `Rows` frame of the page: its eight-byte prefix and one row of 16-bit RGBA samples (524,288 bytes).
const BAND_FRAME: usize = 8 + 524_280;

/// The IR stream of the page: zero samples, which every buffer sees at the same size as any other samples.
fn worst_stream() -> Result<Vec<u8>, String> {
    let row = usize::try_from(u64::from(WIDTH) * 8).map_err(|e| format!("{e}"))?;
    let rows = usize::try_from(HEIGHT).map_err(|e| format!("{e}"))?;
    let samples = vec![0_u8; row * rows];
    let frames = (0..FRAMES)
        .map(|index| AnimFrame {
            delay_ms: u32::try_from(index).unwrap_or(0) * 100,
            samples: samples.clone(),
        })
        .collect();
    ir_gen::stream(&ir_gen::single(Layout::Rgba16, WIDTH, HEIGHT, frames, 0))
}

/// A decoder that writes the frames of the stream from memory. Begin, the header, the FrameStarts and End are small
/// data; every band is the eight-byte `Rows` prefix followed by zeroed memory, which is the stream's own band because
/// the stream's samples are zero.
fn replay_decoder(stream_frames: &[Vec<u8>]) -> Result<String, String> {
    // Begin, ImageHeader, then per frame a FrameStart and HEIGHT bands, then End.
    let bands = usize::try_from(HEIGHT).map_err(|e| format!("{e}"))?;
    if stream_frames.len() != 2 + FRAMES * (1 + bands) + 1 {
        return Err("the stream does not have the expected frame sequence".into());
    }
    let frame = |index: usize| stream_frames.get(index).ok_or("a frame is missing");
    let begin = frame(0)?;
    let header = frame(1)?;
    let start0 = frame(2)?;
    let rows = frame(3)?;
    let start1 = frame(2 + 1 + bands)?;
    let end = frame(stream_frames.len() - 1)?;
    // The small frames are data at 0 in this order: Begin, header, FrameStart 0, FrameStart 1, End.
    let small: Vec<u8> = [begin, header, start0, start1, end]
        .into_iter()
        .flat_map(|bytes| bytes.iter().copied())
        .collect();
    let prefix = rows.get(..8).ok_or("the Rows prefix is cut")?;
    let mut calls = String::new();
    let mut at = 0_usize;
    for bytes in [begin, header, start0] {
        calls.push_str(&format!(
            "(drop (call $write (i64.const {at}) (i64.const {})))\n",
            bytes.len()
        ));
        at += bytes.len();
    }
    for _ in 0..bands {
        calls.push_str(&format!(
            "(drop (call $write (i64.const 4096) (i64.const {BAND_FRAME})))\n"
        ));
    }
    calls.push_str(&format!(
        "(drop (call $write (i64.const {at}) (i64.const {})))\n",
        start1.len()
    ));
    at += start1.len();
    for _ in 0..bands {
        calls.push_str(&format!(
            "(drop (call $write (i64.const 4096) (i64.const {BAND_FRAME})))\n"
        ));
    }
    calls.push_str(&format!(
        "(drop (call $write (i64.const {at}) (i64.const {})))\n",
        end.len()
    ));
    Ok(format!(
        r#"(module
  (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
  (import "opencdr" "write" (func $write (param i64 i64) (result i64)))
  (memory (export "memory") 16 64)
  (data (i32.const 0) "{}")
  (data (i32.const 4096) "{}")
  (func (export "opencdr_decode") (param i64 i32 i32 i64 i64 i32) (result i32)
    {calls}
    (i32.const 0)))"#,
        common::escaped(&small),
        common::escaped(prefix)
    ))
}

/// Runs the encoder module directly under wasmtime on `stream`: the `read` and `write` imports serve the stream and
/// collect the output. Returns the status, the memory size in bytes at the end, and the output.
fn run_directly(encoder: &[u8], stream: Vec<u8>) -> Result<(i32, u64, Vec<u8>), String> {
    struct Io {
        stream: Vec<u8>,
        out: Vec<u8>,
    }
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, encoder).map_err(|e| format!("{e:?}"))?;
    let mut store = wasmtime::Store::new(
        &engine,
        Io {
            stream,
            out: Vec::new(),
        },
    );
    let mut linker = wasmtime::Linker::new(&engine);
    linker
        .func_wrap(
            "opencdr",
            "read",
            |mut caller: wasmtime::Caller<'_, Io>, offset: i64, ptr: i64, len: i64| -> i64 {
                let Some(memory) = caller
                    .get_export("memory")
                    .and_then(wasmtime::Extern::into_memory)
                else {
                    return -1;
                };
                let (Ok(offset), Ok(ptr), Ok(len)) = (
                    usize::try_from(offset),
                    usize::try_from(ptr),
                    usize::try_from(len),
                ) else {
                    return -1;
                };
                let chunk = {
                    let rest = caller.data().stream.get(offset..).unwrap_or(&[]);
                    rest.get(..rest.len().min(len)).unwrap_or(&[]).to_vec()
                };
                if memory.write(&mut caller, ptr, &chunk).is_err() {
                    return -1;
                }
                i64::try_from(chunk.len()).unwrap_or(-1)
            },
        )
        .map_err(|e| format!("{e:?}"))?;
    linker
        .func_wrap(
            "opencdr",
            "write",
            |mut caller: wasmtime::Caller<'_, Io>, ptr: i64, len: i64| -> i64 {
                let Some(memory) = caller
                    .get_export("memory")
                    .and_then(wasmtime::Extern::into_memory)
                else {
                    return -1;
                };
                let (Ok(ptr), Ok(len)) = (usize::try_from(ptr), usize::try_from(len)) else {
                    return -1;
                };
                let mut buf = vec![0_u8; len];
                if memory.read(&caller, ptr, &mut buf).is_err() {
                    return -1;
                }
                caller.data_mut().out.extend_from_slice(&buf);
                i64::try_from(len).unwrap_or(-1)
            },
        )
        .map_err(|e| format!("{e:?}"))?;
    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| format!("{e:?}"))?;
    let encode = instance
        .get_typed_func::<(i32, i64), i32>(&mut store, "opencdr_encode")
        .map_err(|e| format!("{e:?}"))?;
    let status = encode
        .call(&mut store, (0, 0))
        .map_err(|e| format!("{e:?}"))?;
    let memory = instance
        .get_memory(&mut store, "memory")
        .ok_or("the module exports no memory")?;
    let size = u64::try_from(memory.data_size(&store)).map_err(|e| format!("{e}"))?;
    let out = std::mem::take(&mut store.data_mut().out);
    Ok((status, size, out))
}

/// The identity a module is pinned under: the encoder's own, or a fixture's.
fn identity(module: &ModuleSource) -> EncoderInfo {
    match module {
        ModuleSource::Encoder(..) => EncoderInfo {
            name: opencdr_guest_png::PIN.0.to_owned(),
            version: opencdr_guest_png::PIN.1.to_owned(),
        },
        _ => EncoderInfo {
            name: "test-module".to_owned(),
            version: "0.0.0".to_owned(),
        },
    }
}

#[test]
fn wall_1_the_worst_page_disarms_and_the_real_encoder_stays_under_four_mib() -> TestResult {
    let stream = worst_stream()?;
    let frames = common::frames_of(&stream)?;
    let encoder = opencdr_testkit::guest_wasm_bytes(
        "opencdr-guest-png",
        opencdr_testkit::PNG_ENCODER_FLAGS,
        &opencdr_testkit::default_wasm_target_dir(),
    )?;

    // The host run: every module is the real one, pinned by its bytes.
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Png, wat(&replay_decoder(&frames)?)?),
        ModuleSource::Encoder(Format::Png, encoder.clone()),
    ];
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, 1, identity(module)))
        .collect();
    let host = Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|e| e.to_string())?;
    let policy = Policy::builder()
        .kind(Kind::Animation)
        .channels(Channels::Rgba)
        .bit_depth(BitDepth::Sixteen)
        .output_format(Format::Png)
        .max_input_bytes(1 << 20)
        .max_ir_bytes(8 << 20)
        .max_output_bytes(8 << 20)
        .max_memory(64 << 20)
        .max_fuel(1 << 36)
        .max_time(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("{e:?}"))?;
    let disarmed = host
        .disarm(&png_head(), &policy)
        .map_err(|rejected| format!("the worst page was rejected: {rejected:?}"))?;
    let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
    if (decoded.width, decoded.height) != (WIDTH, HEIGHT) || decoded.frames.len() != FRAMES {
        return Err(format!(
            "the output is {}x{} with {} frames",
            decoded.width,
            decoded.height,
            decoded.frames.len()
        ));
    }

    // The direct run: the same module, its memory read after the call.
    let (status, memory, out) = run_directly(&encoder, stream)?;
    // The measured figure the resource model is checked against; shown with `cargo test -- --nocapture`.
    eprintln!("encoder memory at the worst page: {memory} bytes");
    if status != 0 {
        return Err(format!("the encoder returned status {status}"));
    }
    if memory >= MEMORY_CEILING {
        return Err(format!(
            "the encoder's memory is {memory} bytes, over the {MEMORY_CEILING}-byte ceiling"
        ));
    }
    let direct = opencdr_testkit::oracle::decode(&out)?;
    if direct.frames.len() != FRAMES {
        return Err("the direct run's output has the wrong frame count".into());
    }
    Ok(())
}
