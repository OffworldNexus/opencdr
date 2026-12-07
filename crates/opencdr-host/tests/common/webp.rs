//! The WebP encoder's host fixtures (#30, slice 1): the host that loads the WebP module, the native writer's output each module
//! run must reproduce, the test pictures, and the RIFF chunk allow-list (C12). The stream serving, the decoder and the oracle
//! are the testkit's (`opencdr_testkit::{tiff, webp, webp_oracle}`); the module's run is `Host::encode_ir_at`.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    reason = "the fixtures size their own pictures and check nothing they do not build; every decoded length is checked by the test"
)]

use opencdr_host::{EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource};
use opencdr_ir::{AnimFrame, Document, EncoderOptions, Layout};
use opencdr_policy::Format;
use opencdr_testkit::{Guest, guest_bytes, ir_gen, tiff, webp};
use opencdr_webp_writer::encode;

use super::{host_of, identify_bytes, import_fuel, verifier_bytes};

/// The lossy quality the WebP tests use: well inside the range the module admits (`1..=100`).
pub const QUALITY: i32 = 75;

/// The RIFF chunk ids a WebP the writer produces may carry (C12): nothing else, no metadata chunk.
pub const ALLOWED_CHUNKS: [[u8; 4]; 4] = [*b"VP8X", *b"ALPH", *b"VP8 ", *b"VP8L"];

/// A host that loads the real identify and verifier modules and the WebP encoder module, pinned by its bytes.
///
/// # Errors
///
/// A message when an artefact is missing or the host does not load.
pub fn webp_host() -> Result<Host, String> {
    host_of(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Webp, guest_bytes(Guest::WebpEncoder)?),
    ])
}

/// A one-page, one-frame sRGB still of `layout` whose samples are `samples`.
#[must_use]
pub fn still(layout: Layout, width: u32, height: u32, samples: Vec<u8>) -> Document {
    ir_gen::single(
        layout,
        width,
        height,
        vec![AnimFrame {
            delay_ms: 0,
            samples,
        }],
        0,
    )
}

/// Channels per pixel of an 8-bit layout: 3 for RGB8, 4 for RGBA8.
#[must_use]
pub fn channels_of(layout: Layout) -> usize {
    match layout {
        Layout::Rgba8 => 4,
        _ => 3,
    }
}

/// A xorshift64 generator: the noise the WebP fixtures draw from. Its bytes have no structure, so an encoder finds nothing
/// to compress and takes the working set a photograph of noise would (a low-entropy ramp takes far less).
#[derive(Debug, Clone)]
pub struct Xorshift {
    state: u64,
}

impl Xorshift {
    /// A generator from `seed`. Zero is the one state xorshift never leaves, so it is replaced by 1.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }
}

/// The packed samples of a `width` x `height` picture of `layout` drawn from `seed`: one xorshift64 byte per sample.
///
/// # Errors
///
/// A message when the picture does not fit the platform.
pub fn noise(layout: Layout, width: u32, height: u32, seed: u64) -> Result<Vec<u8>, String> {
    let len = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(channels_of(layout) as u64))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .ok_or("the picture does not fit this platform")?;
    let mut rng = Xorshift::new(seed);
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        out.extend_from_slice(&rng.next_u64().to_le_bytes());
    }
    out.truncate(len);
    Ok(out)
}

/// A host of `modules`, each pinned under the identity `identity` gives it.
fn pinned_host(
    modules: Vec<ModuleSource>,
    identity: impl Fn(&ModuleSource) -> (&'static str, &'static str),
) -> Result<Host, String> {
    let pins = modules
        .iter()
        .map(|module| {
            let (name, version) = identity(module);
            ModulePin::for_module(
                module,
                1,
                EncoderInfo {
                    name: name.to_owned(),
                    version: version.to_owned(),
                },
            )
        })
        .collect();
    Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|error| error.to_string())
}

/// The host of a PNG input written as WebP: the real identify, verifier and PNG decoder, and the real WebP encoder, each
/// under its own pin.
///
/// # Errors
///
/// A message when a module cannot be built or the host refuses it.
pub fn png_to_webp_host() -> Result<Host, String> {
    pinned_host(
        vec![
            ModuleSource::Identify(identify_bytes()?),
            ModuleSource::Verifier(verifier_bytes()?),
            ModuleSource::Decoder(Format::Png, guest_bytes(Guest::PngDecoder)?),
            ModuleSource::Encoder(Format::Webp, guest_bytes(Guest::WebpEncoder)?),
        ],
        |module| match module {
            ModuleSource::Decoder(..) => opencdr_guest_png::DECODER_PIN,
            ModuleSource::Encoder(..) => opencdr_guest_webp::ENCODER_PIN,
            _ => ("test-module", "0.0.0"),
        },
    )
}

/// The host with the hostile decoder in the PNG decoder's place and the real WebP encoder, each under its own pin.
///
/// # Errors
///
/// A message when a module cannot be built or the host refuses it.
pub fn hostile_webp_host() -> Result<Host, String> {
    pinned_host(
        vec![
            ModuleSource::Identify(identify_bytes()?),
            ModuleSource::Verifier(verifier_bytes()?),
            ModuleSource::Decoder(Format::Png, guest_bytes(Guest::Hostile)?),
            ModuleSource::Encoder(Format::Webp, guest_bytes(Guest::WebpEncoder)?),
        ],
        |module| match module {
            ModuleSource::Decoder(..) => opencdr_hostile::PIN,
            ModuleSource::Encoder(..) => opencdr_guest_webp::ENCODER_PIN,
            _ => ("test-module", "0.0.0"),
        },
    )
}

/// The pixel of a smooth test picture at (`x`, `y`) of a `w`-wide picture, as `[r, g, b, a]`. The gradient runs on all three
/// colour channels; with `alpha` the opacity falls from 255 to 128 across the picture.
#[must_use]
pub fn gradient_pixel(alpha: bool, x: usize, y: usize, w: usize) -> [u8; 4] {
    let t = ((x + y) * 4).min(255);
    let a = if alpha {
        255 - (x * 127 / w.saturating_sub(1).max(1)) as u8
    } else {
        255
    };
    [t as u8, (255 - t) as u8, (128 + t / 4) as u8, a]
}

/// The packed samples of the smooth picture of `width` x `height`: RGB when `alpha` is false, RGBA when true.
#[must_use]
pub fn gradient(width: usize, height: usize, alpha: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let pixel = gradient_pixel(alpha, x, y, width);
            out.extend_from_slice(if alpha { &pixel[..] } else { &pixel[..3] });
        }
    }
    out
}

/// The native writer's output for `stream`: the reference every module run must reproduce byte for byte.
///
/// # Errors
///
/// A message carrying the writer's status when it refuses the stream.
pub fn native_webp(
    quality: i32,
    options: EncoderOptions,
    stream: &[u8],
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    encode(
        quality,
        options,
        |offset, buf: &mut [u8]| tiff::serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )
    .map_err(|error| format!("the native writer refused: status {}", error.status()))?;
    Ok(out)
}

/// Checks that `webp` is a RIFF WebP whose chunks are all on the allow-list (C12): the header and sizes hold, and no
/// metadata chunk is present.
///
/// # Errors
///
/// A message naming the first chunk that is not allowed, or the chunk walk's own error.
pub fn check_chunk_allow_list(webp_bytes: &[u8]) -> Result<(), String> {
    for id in webp::riff_chunks(webp_bytes)? {
        if !ALLOWED_CHUNKS.contains(&id) {
            return Err(format!(
                "the output carries the chunk {:?}, which the allow-list does not name",
                String::from_utf8_lossy(&id)
            ));
        }
    }
    Ok(())
}
