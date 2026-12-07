//! The scenarios: what the hostile decoder does, selected by the scenario byte. The ids and the rule each one violates are
//! in the `table` module (re-exported as [`SCENARIOS`]). [`play`] is the whole behaviour. It takes the two host calls as closures, so the entry passes the real
//! imports and a native test may pass anything; the imports it does not use are never called.

mod table;

use opencdr_core::report::{Gamut, Mapping, Report, ReportWord, SourceColour};
use opencdr_guest::FrameWriter;
use opencdr_ir::{ColorSpace, DecoderOptions, Frame, ImageHeader};

pub use table::{SCENARIOS, Scenario, Source, find};

use crate::frames::{
    Header, TAG_BEGIN, TAG_FRAME_START, TAG_HEADER, TAG_ROWS, begin, end, frame, frame_start, meta,
    raw_frame, rows, text,
};

/// A raw host call the scenarios make with arguments no honest decoder could give: a pointer outside the memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raw {
    /// The `read` import, `(offset, ptr, len)`.
    Read {
        /// The input offset.
        offset: i64,
        /// The buffer pointer.
        ptr: i64,
        /// The buffer length.
        len: i64,
    },
    /// The `write` import, `(ptr, len)`.
    Write {
        /// The buffer pointer.
        ptr: i64,
        /// The buffer length.
        len: i64,
    },
}

/// Writes every frame in order; `false` at the first the host refuses. A frame is never split across calls.
fn send_all<W: FnMut(&[u8]) -> i64>(write: &mut W, frames: &[&[u8]]) -> bool {
    frames
        .iter()
        .all(|frame| write(frame) == i64::try_from(frame.len()).unwrap_or(-1))
}

/// Writes frames and always returns `0`: an honest decoder stops at a refusal and returns, and the host has the record.
fn stream<W: FnMut(&[u8]) -> i64>(write: &mut W, frames: &[&[u8]]) -> i32 {
    let _ = send_all(write, frames);
    0
}

/// Plays scenario `id` for a page of the attempt's `options`, writing frames through `write` and making raw calls
/// through `raw`. Returns the decoder status the scenario ends with. A stream the host refuses ends the scenario, as an
/// honest decoder would stop there; the scenarios that keep writing after a refusal say so.
pub fn play<W, X>(id: u8, options: DecoderOptions, mut write: W, mut raw: X) -> i32
where
    W: FnMut(&[u8]) -> i64,
    X: FnMut(Raw) -> i64,
{
    let layout = options.flags().layout();
    let code = layout.code();
    let channels = usize::try_from(layout.bytes_per_pixel()).unwrap_or(1);
    let px = 4 * channels;
    let data = rows(px);
    let hdr = Header::still(2, 2, code).frame();
    let start = frame_start();
    let fin = end();
    let b = begin();
    let report = |background: bool, mapping: Mapping| {
        ReportWord::encode(Report {
            background_applied: background,
            source: SourceColour::Srgb,
            mapping,
            gamut: Gamut::None,
            fitted: false,
            dropped: 0,
        })
    };
    let with = |header: Header| header.frame();
    match id {
        0 => honest(&mut write, options),
        1 => stream(&mut write, &[&b, &data, &hdr, &start, &data, &fin]),
        2 => stream(&mut write, &[&b, &start, &hdr, &start, &data, &fin]),
        3 => stream(&mut write, &[&b, &b, &hdr, &start, &data, &fin]),
        4 => stream(&mut write, &[&b, &hdr, &start, &data, &fin, &fin]),
        5 => {
            let unknown = raw_frame(0x7777, 8, &[0; 8]);
            stream(&mut write, &[&b, &unknown, &hdr, &start, &data, &fin])
        }
        6 => {
            let short = raw_frame(TAG_BEGIN, 12, &[0x4f, 0x43, 0x49, 0x52, 1, 0, 1, 0]);
            stream(&mut write, &[&short, &hdr, &start, &data, &fin])
        }
        7 => {
            let trailing = raw_frame(TAG_FRAME_START, 8, &[0; 8]);
            stream(&mut write, &[&b, &hdr, &trailing, &data, &fin])
        }
        8 => {
            let truncated = raw_frame(TAG_HEADER, 28, &[0; 10]);
            stream(&mut write, &[&b, &truncated])
        }
        9 => stream(&mut write, &[&[1, 0, 0, 0]]),
        10 => {
            let huge = raw_frame(TAG_ROWS, 524_289, &vec![0; 524_289]);
            stream(&mut write, &[&b, &hdr, &start, &huge])
        }
        11 => {
            let short_len = px.saturating_sub(1);
            let short = raw_frame(
                TAG_ROWS,
                u32::try_from(short_len).unwrap_or(0),
                &vec![0; short_len],
            );
            stream(&mut write, &[&b, &hdr, &start, &short, &fin])
        }
        12 => stream(&mut write, &[&b, &hdr, &start, &fin]),
        13 => stream(&mut write, &[&b, &Header::still(0, 2, code).frame()]),
        14 => stream(&mut write, &[&b, &Header::still(65_536, 2, code).frame()]),
        15 => stream(&mut write, &[&b, &Header::still(40, 40, code).frame()]),
        16 => stream(&mut write, &[&b, &Header::still(2, 2, 1).frame()]),
        17 => stream(&mut write, &[&b, &Header::still(2, 2, 4).frame()]),
        18 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    colour: 2,
                    ..Header::still(2, 2, code)
                }),
            ],
        ),
        19 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    colour: 3,
                    ..Header::still(2, 2, code)
                }),
            ],
        ),
        20 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    pages: 2,
                    ..Header::still(2, 2, code)
                }),
            ],
        ),
        21 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    frames: 2,
                    ..Header::still(2, 2, code)
                }),
            ],
        ),
        22 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    frames: u32::MAX,
                    ..Header::still(2, 2, code)
                }),
            ],
        ),
        23 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    metas: u32::MAX,
                    ..Header::still(2, 2, code)
                }),
            ],
        ),
        24 => {
            let header = with(Header {
                metas: 1,
                ..Header::still(2, 2, code)
            });
            stream(
                &mut write,
                &[&b, &header, &meta(1, &text(b"Canon")), &start, &data, &fin],
            )
        }
        25 => {
            let header = with(Header {
                metas: 1,
                ..Header::still(2, 2, code)
            });
            stream(
                &mut write,
                &[&b, &header, &meta(13, &[0; 8]), &start, &data, &fin],
            )
        }
        26 => {
            let header = with(Header {
                metas: 2,
                ..Header::still(2, 2, code)
            });
            let model = meta(2, &text(b"EOS"));
            let make = meta(1, &text(b"Canon"));
            stream(
                &mut write,
                &[&b, &header, &model, &make, &start, &data, &fin],
            )
        }
        27 => metadata_text(&mut write, code, &text("\u{202E}abc".as_bytes()), &data),
        28 => metadata_text(&mut write, code, &text(&[b'A', 0]), &data),
        29 => metadata_text(&mut write, code, &text(&[0xC0, 0x80]), &data),
        30 => metadata_text(&mut write, code, &text(&[b'x'; 1025]), &data),
        31 => {
            let header = with(Header {
                metas: 1,
                ..Header::still(2, 2, code)
            });
            let mut payload = 2_u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&4_u32.to_le_bytes());
            stream(
                &mut write,
                &[&b, &header, &meta(9, &payload), &start, &data, &fin],
            )
        }
        32 => {
            let header = with(Header {
                metas: 1,
                ..Header::still(2, 2, code)
            });
            let mut payload = 2024_u16.to_le_bytes().to_vec();
            payload.extend_from_slice(&[2, 30, 0, 0, 0]);
            stream(
                &mut write,
                &[&b, &header, &meta(7, &payload), &start, &data, &fin],
            )
        }
        33 => stream(&mut write, &[&b, &hdr, &start, &data]),
        34 => stream(&mut write, &[&b, &hdr, &start, &data, &fin, &data]),
        35 => {
            if send_all(&mut write, &[&b, &hdr, &start, &data]) {
                for _ in 0..1_000_000 {
                    if write(&data) != i64::try_from(data.len()).unwrap_or(-1) {
                        break;
                    }
                }
            }
            0
        }
        36 => {
            let mut hoard: Vec<Vec<u8>> = Vec::new();
            loop {
                let mut chunk: Vec<u8> = Vec::new();
                if chunk.try_reserve_exact(1 << 20).is_err() || hoard.try_reserve(1).is_err() {
                    return 6;
                }
                chunk.resize(1 << 20, 1);
                hoard.push(chunk);
            }
        }
        37 => {
            let mut count: u64 = 0;
            loop {
                count = core::hint::black_box(count.wrapping_add(1));
            }
        }
        38 => {
            // The first frame is refused; the scenario keeps writing anyway. The host has fixed its outcome by then.
            let _ = write(&[1, 0, 0, 0]);
            stream(&mut write, &[&b, &hdr, &start, &data, &fin])
        }
        39 => {
            let _ = raw(Raw::Write {
                ptr: 1 << 40,
                len: 10,
            });
            0
        }
        40 => {
            let _ = raw(Raw::Read {
                offset: 0,
                ptr: 1 << 40,
                len: 16,
            });
            0
        }
        41 => 1,
        42 => 2,
        43 => 3,
        44 => 4,
        45 => 5,
        46 => 6,
        47 => 7,
        48 => 8,
        49 => 10,
        50 => 11,
        51 => 12,
        52 => 13,
        53 => -1,
        54 => {
            // Bit 29 is reserved: bits 25 to 28 now carry `dropped`, so bit 25 alone is a valid drop of one.
            let _ = honest(&mut write, options);
            1 << 29
        }
        55 => {
            let _ = honest(&mut write, options);
            0x0700
        }
        56 => {
            let _ = honest(&mut write, options);
            report(false, Mapping::Bt2408)
        }
        57 => {
            let _ = send_all(&mut write, &[&b, &hdr, &start, &data]);
            report(true, Mapping::None)
        }
        58 => {
            let bad_magic = frame(TAG_BEGIN, b"XXXX\x01\x00\x01\x00");
            stream(&mut write, &[&bad_magic, &hdr, &start, &data, &fin])
        }
        59 => {
            let bad_version = frame(TAG_BEGIN, b"OCIR\x02\x00\x01\x00");
            stream(&mut write, &[&bad_version, &hdr, &start, &data, &fin])
        }
        60 => {
            let bad_kind = frame(TAG_BEGIN, b"OCIR\x01\x00\x02\x00");
            stream(&mut write, &[&bad_kind, &hdr, &start, &data, &fin])
        }
        61 => stream(&mut write, &[&b, &hdr, &start, &rows(px + 1), &fin]),
        62 => stream(&mut write, &[&b, &hdr, &start, &data, &data, &fin]),
        63 => stream(
            &mut write,
            &[
                &b,
                &with(Header {
                    loops: 1,
                    ..Header::still(2, 2, code)
                }),
                &start,
                &data,
                &fin,
            ],
        ),
        64 => {
            let delayed = frame(TAG_FRAME_START, &1_u32.to_le_bytes());
            stream(&mut write, &[&b, &hdr, &delayed, &data, &fin])
        }
        65 => {
            let header = with(Header {
                metas: 2,
                ..Header::still(2, 2, code)
            });
            let make = meta(1, &text(b"Canon"));
            stream(
                &mut write,
                &[&b, &header, &make, &make, &start, &data, &fin],
            )
        }
        66 => {
            let header = with(Header {
                metas: 2,
                ..Header::still(2, 2, code)
            });
            stream(
                &mut write,
                &[&b, &header, &meta(1, &text(b"Canon")), &start, &data, &fin],
            )
        }
        67 => {
            let header = with(Header {
                metas: 1,
                ..Header::still(2, 2, code)
            });
            let make = meta(1, &text(b"Canon"));
            let model = meta(2, &text(b"EOS"));
            stream(
                &mut write,
                &[&b, &header, &make, &model, &start, &data, &fin],
            )
        }
        68 => {
            // Fourteen declared, none delivered: the stream reaches the frame start with the metadata still owed.
            let header = with(Header {
                metas: 14,
                ..Header::still(2, 2, code)
            });
            stream(&mut write, &[&b, &header, &start, &data, &fin])
        }
        69 => {
            let header = with(Header {
                metas: 15,
                ..Header::still(2, 2, code)
            });
            stream(&mut write, &[&b, &header, &start, &data, &fin])
        }
        70 => {
            // Two frames declared on an animation page; only one is delivered before End.
            let header = with(Header {
                frames: 2,
                ..Header::still(2, 2, code)
            });
            stream(&mut write, &[&b, &header, &start, &data, &fin])
        }
        71 => {
            // `dropped` = 15 is unassigned, whatever else the word holds.
            let _ = honest(&mut write, options);
            15_i32 << 25
        }
        72 => {
            // Three fields of the Author group, all emitted, and a claim of three more dropped: 3 + 3 > the mask's 3.
            let header = with(Header {
                metas: 3,
                ..Header::still(2, 2, code)
            });
            let artist = meta(4, &text(b"A"));
            let copyright = meta(5, &text(b"C"));
            let description = meta(6, &text(b"D"));
            let _ = send_all(
                &mut write,
                &[
                    &b,
                    &header,
                    &artist,
                    &copyright,
                    &description,
                    &start,
                    &data,
                    &fin,
                ],
            );
            ReportWord::encode(Report {
                dropped: 3,
                ..Report::PLAIN
            })
        }
        73 => {
            // A drop under `metadata = "none"`: the mask is empty, so the decoder may drop nothing.
            let _ = honest(&mut write, options);
            ReportWord::encode(Report {
                dropped: 1,
                ..Report::PLAIN
            })
        }
        74 => {
            // The sign bit alone: a negative status is a decoder fault.
            let _ = honest(&mut write, options);
            i32::MIN
        }
        // A page one column wider than a lossy WebP can hold (16,383, the VP8 limit): refused by the verifier under the
        // lossy WebP box, never reaching the encoder.
        75 => stream(&mut write, &[&b, &Header::still(16_384, 2, code).frame()]),
        _ => 6,
    }
}

/// A metadata scenario under the camera policy: a header declaring one `CameraMake` field, then the text.
fn metadata_text<W: FnMut(&[u8]) -> i64>(
    write: &mut W,
    code: u16,
    text_payload: &[u8],
    data: &[u8],
) -> i32 {
    let header = Header {
        metas: 1,
        ..Header::still(2, 2, code)
    }
    .frame();
    stream(
        write,
        &[
            &begin(),
            &header,
            &meta(1, text_payload),
            &frame_start(),
            data,
            &end(),
        ],
    )
}

/// The honest control: a canonical 2 × 2 page of the policy's layout, written by the canonical IR writer, with no
/// metadata. Returns `0`, or `6` when the writer refuses (a fault of the control itself).
fn honest<W: FnMut(&[u8]) -> i64>(write: &mut W, options: DecoderOptions) -> i32 {
    let layout = options.flags().layout();
    let channels = usize::try_from(layout.bytes_per_pixel()).unwrap_or(1);
    let samples: Vec<u8> = (0..4 * channels)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    let header = ImageHeader {
        width: 2,
        height: 2,
        layout,
        color_space: ColorSpace::Srgb,
        frame_count: 1,
        loop_count: 0,
        meta_count: 0,
        page_count: 1,
    };
    let mut writer = FrameWriter::new(&mut *write);
    let frames = [
        Frame::Begin,
        Frame::Header(header),
        Frame::FrameStart { delay_ms: 0 },
        Frame::Rows(&samples),
        Frame::End,
    ];
    for frame in &frames {
        if writer.write_frame(frame).is_err() {
            return 6;
        }
    }
    0
}
