//! WALL-2 (guests have no powers) for the WebP encoder: the encoder's artefact carries only what it needs. The encoder tree links
//! the two codecs (`webp-lossy` for VP8, `image-webp` for VP8L) and no SIMD crate, no PNG reader and no deflate crate, read with
//! `cargo tree`, a query that builds nothing. The shipped module imports exactly `read` and `write`, exports exactly `memory` and
//! `opencdr_encode`, and validates with no SIMD, atomic or threads feature. The host's load check refuses an encoder that
//! imports beyond the pair or uses SIMD, before any instance exists.

mod common;

use common::{TestResult, identify_bytes, verifier_bytes, wat};
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, HostError, ModulePin, ModulePins, ModuleSource,
    Role, ShapeFault,
};
use opencdr_policy::Format;
use opencdr_testkit::{Guest, cargo, guest_bytes};
use wasmparser::{Parser, Payload, Validator, WasmFeatures};

/// The normal-dependency graph of `opencdr-guest-webp` in its encoder feature set, as `cargo tree` prints it.
fn encoder_graph() -> Result<String, String> {
    cargo(&[
        "tree",
        "-p",
        "opencdr-guest-webp",
        "--no-default-features",
        "--features",
        "encoder",
        "-e",
        "normal",
        "--locked",
    ])
}

/// Whether the crate `name` appears in a `cargo tree` listing as a node (its name is a whole word of the line).
fn links(tree: &str, name: &str) -> bool {
    tree.lines()
        .any(|line| line.split_whitespace().any(|word| word == name))
}

/// The two codecs and their dependencies, which only the encoder feature of `opencdr-guest-webp` may link.
const CODECS: [&str; 4] = ["webp-lossy", "image-webp", "byteorder-lite", "quick-error"];

#[test]
fn wall_2_the_public_crate_links_no_webp_codec_and_the_encoder_feature_does() -> TestResult {
    // The public crate names the encoder's pin only, so its tree holds no codec. The positive control: the encoder
    // feature of the guest does list them, so the probe is not blind.
    let public = cargo(&["tree", "-p", "opencdr", "-e", "normal", "--locked"])?;
    let encoder = encoder_graph()?;
    for codec in CODECS {
        if links(&public, codec) {
            return Err(format!(
                "the public crate links `{codec}`, a WebP codec it must not link. Graph:\n{public}"
            ));
        }
        if !links(&encoder, codec) {
            return Err(format!(
                "the WebP encoder feature does not link `{codec}`: the probe is blind. Graph:\n{encoder}"
            ));
        }
    }
    Ok(())
}

#[test]
fn wall_2_the_webp_encoder_tree_links_its_two_codecs_and_no_simd_png_or_deflate() -> TestResult {
    let tree = encoder_graph()?;
    for required in ["webp-lossy", "image-webp", "opencdr-webp-writer"] {
        if !links(&tree, required) {
            return Err(format!(
                "the WebP encoder does not link `{required}`: the probe is blind. Graph:\n{tree}"
            ));
        }
    }
    for banned in ["simd", "wide", "png", "flate2", "fdeflate"] {
        if links(&tree, banned) {
            return Err(format!(
                "the WebP encoder links `{banned}`, which the trust gate forbids. Graph:\n{tree}"
            ));
        }
    }
    Ok(())
}

/// The import and export names of a module, and the bytes of its `target_features` custom section.
struct Shape {
    imports: Vec<String>,
    exports: Vec<String>,
    target_features: Vec<u8>,
}

/// Reads the imports, the exports and the `target_features` section of `bytes` with `wasmparser`.
fn shape_of(bytes: &[u8]) -> Result<Shape, String> {
    let mut shape = Shape {
        imports: Vec::new(),
        exports: Vec::new(),
        target_features: Vec::new(),
    };
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(|error| error.to_string())? {
            Payload::ImportSection(reader) => {
                for import in reader.into_imports() {
                    let import = import.map_err(|error| error.to_string())?;
                    shape
                        .imports
                        .push(format!("{}.{}", import.module, import.name));
                }
            }
            Payload::ExportSection(reader) => {
                for export in reader {
                    let export = export.map_err(|error| error.to_string())?;
                    shape.exports.push(export.name.to_owned());
                }
            }
            Payload::CustomSection(section) if section.name() == "target_features" => {
                shape.target_features.extend_from_slice(section.data());
            }
            _ => {}
        }
    }
    Ok(shape)
}

#[test]
fn wall_2_the_shipped_webp_module_imports_read_and_write_and_has_no_simd_or_atomics() -> TestResult
{
    let bytes = guest_bytes(Guest::WebpEncoder)?;
    let shape = shape_of(&bytes)?;
    if shape.imports != ["opencdr.read", "opencdr.write"] {
        return Err(format!(
            "the module imports {:?}, not read and write",
            shape.imports
        ));
    }
    let mut exports = shape.exports.clone();
    exports.sort();
    if exports != ["memory", "opencdr_encode"] {
        return Err(format!(
            "the module exports {exports:?}, not memory and opencdr_encode"
        ));
    }
    for forbidden in [b"simd128".as_slice(), b"atomics".as_slice()] {
        if shape
            .target_features
            .windows(forbidden.len())
            .any(|window| window == forbidden)
        {
            return Err(format!(
                "the module's target_features name {}",
                String::from_utf8_lossy(forbidden)
            ));
        }
    }
    // The encoder role's features (the host's own set): no SIMD, no threads, no atomics.
    let features = WasmFeatures::MVP
        | WasmFeatures::MUTABLE_GLOBAL
        | WasmFeatures::SIGN_EXTENSION
        | WasmFeatures::SATURATING_FLOAT_TO_INT
        | WasmFeatures::MULTI_VALUE
        | WasmFeatures::REFERENCE_TYPES
        | WasmFeatures::BULK_MEMORY;
    Validator::new_with_features(features)
        .validate_all(&bytes)
        .map_err(|error| {
            format!("the module does not validate without SIMD and threads: {error}")
        })?;
    Ok(())
}

/// A host of the real identify and verifier modules and `encoder` as the WebP encoder, each pinned by its own bytes; the
/// encoder is pinned under the identity its crate declares. The outer result is the artefacts, the inner the host's load.
fn host_with_webp(encoder: Vec<u8>) -> Result<Result<Host, HostError>, String> {
    let encoder_identity = EncoderInfo {
        name: opencdr_guest_webp::ENCODER_PIN.0.to_owned(),
        version: opencdr_guest_webp::ENCODER_PIN.1.to_owned(),
    };
    let fixture = EncoderInfo {
        name: "test-module".to_owned(),
        version: "0.0.0".to_owned(),
    };
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Webp, encoder),
    ];
    let pins = modules
        .iter()
        .map(|module| {
            let identity = match module {
                ModuleSource::Encoder(..) => encoder_identity.clone(),
                _ => fixture.clone(),
            };
            ModulePin::for_module(module, ABI_VERSION, identity)
        })
        .collect();
    Ok(Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: opencdr_host::testkit::import_fuel(),
    }))
}

/// An encoder-shaped module with `extra` added to its body: the `read` and `write` pair, one memory, the entry point.
fn encoder_with(extra_import: &str, extra_body: &str) -> String {
    format!(
        r#"(module
          (import "opencdr" "read" (func (param i64 i64 i64) (result i64)))
          (import "opencdr" "write" (func (param i64 i64) (result i64)))
          {extra_import}
          (memory (export "memory") 1)
          (func (export "opencdr_encode") (param i32 i64) (result i32) i32.const 0)
          {extra_body}
        )"#
    )
}

#[test]
fn wall_2_a_webp_encoder_importing_beyond_read_and_write_is_refused_at_load() -> TestResult {
    let module = encoder_with(
        r#"(import "env" "clock_time_get" (func (param i32 i64 i32) (result i32)))"#,
        "",
    );
    match host_with_webp(wat(&module)?)? {
        Err(HostError::Shape {
            role: Role::Encoder,
            fault: ShapeFault::Imports,
            ..
        }) => Ok(()),
        Err(other) => Err(format!("expected an import refusal, got {other}")),
        Ok(_) => Err("an encoder importing a clock was loaded".into()),
    }
}

#[test]
fn wall_2_a_webp_encoder_with_a_simd_instruction_is_refused_at_load() -> TestResult {
    let module = encoder_with("", "(func (drop (v128.const i64x2 0 0)))");
    match host_with_webp(wat(&module)?)? {
        Err(HostError::Shape {
            role: Role::Encoder,
            fault: ShapeFault::Invalid,
            ..
        }) => Ok(()),
        Err(other) => Err(format!("expected an invalid-shape refusal, got {other}")),
        Ok(_) => Err("an encoder with a SIMD instruction was loaded".into()),
    }
}
