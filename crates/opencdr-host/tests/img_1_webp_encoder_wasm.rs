//! IMG-1 on the real WebP encoder module (#30, slice 1). The module is built for wasm32 and pinned by its bytes. Three claims
//! are checked on it: the host loads it under the pin its crate declares and refuses the same pin on other bytes; every still
//! it writes, lossy and lossless, in RGB8 and RGBA8, at odd and even sizes, is a RIFF WebP on the chunk allow-list that the
//! independent decoder reads at its size; and libwebp, through Pillow, reads each one (lossless to exactly the IR's samples,
//! lossy at its size). Each run goes through `Host::encode_ir_at`: the real imports, limiter and classification.
//!
//! The run goes through `encode_ir_at`, which runs the module under the test's own limits with no policy in front of it.
//! WebP is offered by the policy (`Format::enabled`), so `Host::disarm` reaches the same module through the policy's
//! output table; `img_2_webp_max_side.rs` runs that path end to end.

mod common;

use common::webp::{QUALITY, channels_of, check_chunk_allow_list, noise, still, webp_host};
use common::{TestResult, encoder_limits, identify_bytes, verifier_bytes};
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource, Role,
};
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::Format;
use opencdr_testkit::webp_fidelity::{check_lossy_alpha, translucent_first_pixel};
use opencdr_testkit::{Guest, guest_bytes, ir_gen, webp, webp_oracle::Case};

/// The sizes IMG-1 runs at: odd and even on each axis, the one-pixel corners, and a picture wider than one band.
const SIZES: [(u32, u32); 9] = [
    (1, 1),
    (1, 2),
    (2, 1),
    (3, 5),
    (16, 17),
    (17, 16),
    (33, 17),
    (31, 31),
    (700, 9),
];

/// The identity the WebP module's pin declares: the writer's own name and version.
fn webp_identity() -> EncoderInfo {
    EncoderInfo {
        name: opencdr_guest_webp::ENCODER_PIN.0.to_owned(),
        version: opencdr_guest_webp::ENCODER_PIN.1.to_owned(),
    }
}

#[test]
fn img_1_the_webp_encoder_loads_under_the_pin_its_crate_declares() -> TestResult {
    let encoder = guest_bytes(Guest::WebpEncoder)?;
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Webp, encoder),
    ];
    let pins = modules
        .iter()
        .map(|module| {
            let identity = match module {
                ModuleSource::Encoder(..) => webp_identity(),
                _ => EncoderInfo {
                    name: "test-module".to_owned(),
                    version: "0.0.0".to_owned(),
                },
            };
            ModulePin::for_module(module, ABI_VERSION, identity)
        })
        .collect();
    let host = Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: opencdr_host::testkit::import_fuel(),
    })
    .map_err(|err| err.to_string())?;
    if host.encoder_formats() != [Format::Webp] {
        return Err(format!(
            "the host loaded encoders {:?}, not the WebP encoder",
            host.encoder_formats()
        ));
    }
    let loaded = host
        .load_report()
        .iter()
        .any(|report| report.role == Role::Encoder && report.format == Some(Format::Webp));
    if loaded {
        Ok(())
    } else {
        Err("the load report does not name the WebP encoder".into())
    }
}

#[test]
fn img_1_the_webp_encoder_pin_refuses_other_bytes() -> TestResult {
    // The hostile path of the load check: the WebP module's pin (from the WebP bytes) on the PNG encoder's bytes. Every other
    // module is pinned correctly, so the encoder's digest is the only thing that differs.
    let webp_bytes = guest_bytes(Guest::WebpEncoder)?;
    let png = guest_bytes(Guest::PngEncoder)?;
    let identify = ModuleSource::Identify(identify_bytes()?);
    let verifier = ModuleSource::Verifier(verifier_bytes()?);
    let pinned = ModuleSource::Encoder(Format::Webp, webp_bytes);
    let pins = vec![
        ModulePin::for_module(&identify, ABI_VERSION, identity_of(&identify)),
        ModulePin::for_module(&verifier, ABI_VERSION, identity_of(&verifier)),
        ModulePin::for_module(&pinned, ABI_VERSION, webp_identity()),
    ];
    let refused = Host::new(HostConfig {
        modules: vec![identify, verifier, ModuleSource::Encoder(Format::Webp, png)],
        pins: ModulePins::new(pins),
        import_fuel: opencdr_host::testkit::import_fuel(),
    });
    if refused.is_ok() {
        return Err("a module whose bytes differ from its pin was loaded".into());
    }
    Ok(())
}

/// The identity of a fixture module in the pin table (the encoder's is [`webp_identity`]).
fn identity_of(module: &ModuleSource) -> EncoderInfo {
    match module {
        ModuleSource::Encoder(..) => webp_identity(),
        _ => EncoderInfo {
            name: "test-module".to_owned(),
            version: "0.0.0".to_owned(),
        },
    }
}

#[test]
fn img_1_the_webp_module_writes_lossy_and_lossless_stills_that_libwebp_reads() -> TestResult {
    let host: Host = webp_host()?;
    let limits = encoder_limits(64 << 20, 512 << 20);
    let mut cases = Vec::new();
    let mut seed = 500_u64;
    for layout in [Layout::Rgb8, Layout::Rgba8] {
        for lossless in [false, true] {
            for (width, height) in SIZES {
                seed += 1;
                let samples = translucent_first_pixel(
                    channels_of(layout),
                    noise(layout, width, height, seed)?,
                );
                let stream = ir_gen::stream(&still(layout, width, height, samples.clone()))?;
                let what = format!("{layout:?} {width}x{height} lossless={lossless}");
                let written = host
                    .encode_ir_at(
                        Format::Webp,
                        QUALITY,
                        EncoderOptions::new(lossless, false),
                        &stream,
                        &limits,
                    )
                    .map_err(|rejected| {
                        format!("{what}: the encoder run was refused: {:?}", rejected.code())
                    })?
                    .bytes;
                check_chunk_allow_list(&written).map_err(|error| format!("{what}: {error}"))?;
                let decoded = webp::decode(&written).map_err(|error| format!("{what}: {error}"))?;
                if (decoded.width, decoded.height) != (width, height) {
                    return Err(format!(
                        "{what}: decoded at {}x{}",
                        decoded.width, decoded.height
                    ));
                }
                let channels = channels_of(layout);
                if lossless {
                    cases.push(Case::Exact {
                        webp: written,
                        width,
                        height,
                        channels,
                        samples,
                    });
                } else {
                    check_lossy_alpha(&what, channels_of(layout), &samples, &decoded)?;
                    cases.push(Case::Decodes {
                        webp: written,
                        width,
                        height,
                    });
                }
            }
        }
    }
    if cases.len() < 36 {
        return Err(format!("only {} stills were checked", cases.len()));
    }
    opencdr_testkit::webp_oracle::check("img_1_webp_module", &cases)
}
