//! Test artefacts shared by the OpenCDR crates: the guest modules the tests load from `dist/guests` (built once by
//! `make rs-test` through [`build_all`], from the one list of flags in this crate), the verifier module that `make verifier`
//! produces, the valid-IR generator ([`ir_gen`]), the independent PNG reader ([`oracle`], which owns the one pin of `png`),
//! the PNG and EXIF writers the fixtures use ([`pngs`], [`exif`]). Every failure names what to do; nothing is skipped
//! silently. The crate has no dependency on the host or the policy, and no guest crate depends on it.

pub mod artefacts;
pub mod exif;
pub mod ir_gen;
pub mod oracle;
pub mod pngs;
pub mod tiff;
pub mod tiff_oracle;

pub use artefacts::{
    GUESTS_DIR, Guest, build_all, guest_bytes, guest_path, guests_dir, workspace_root,
};

/// The independent PNG reader the tests and the fuzz targets decode with. Re-exported so a caller names one pin.
pub use png;

use std::path::{Path, PathBuf};
use std::process::Command;

/// How to install the wasm32 target the builds need.
pub const SETUP: &str = "rustup target add wasm32-unknown-unknown";

/// The wasm target of every guest module.
pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// The codegen flags of the identify module: `mvp` keeps bulk memory out of the codegen, and the stack and the one
/// memory are fixed at 256 KiB (`crates/opencdr-guest-identify/tests/wall_2_identify_wasm.rs`).
pub const WASM_FLAGS: &str = "-C target-cpu=mvp -C link-arg=-zstack-size=16384 \
    -C link-arg=--initial-memory=262144 -C link-arg=--max-memory=262144";

/// The link flags of the PNG and APNG encoder module: a 256 KiB shadow stack and a 16 MiB declared memory maximum
/// (the host's limiter caps it lower). Rust's std is linked, so bulk memory is part of the module, and the host's
/// load check (the encoder role of `opencdr-host`) is the owner of what the module may contain.
pub const PNG_ENCODER_FLAGS: &str =
    "-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=16777216";

/// The link flags of the PNG decoder module and of the hostile test decoder: the same shadow stack, and a 1 GiB declared
/// memory maximum. The host's limiter caps every run lower (`max_memory`), so the maximum only bounds what the module may
/// ask for.
pub const PNG_DECODER_FLAGS: &str =
    "-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=1073741824";

/// The link flags of the TIFF encoder module: a 256 KiB shadow stack and the decoders' 1 GiB declared memory maximum. A
/// page's held compressed strips grow with its pixels (ADR-0003 decision 3), so a 16 MiB maximum would refuse a page the
/// policy's `max_memory` admits, as an internal error; the host's limiter caps each run at `max_memory` instead.
pub const TIFF_ENCODER_FLAGS: &str =
    "-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=1073741824";

/// The feature set of the PNG encoder module: the default role, with no PNG reader linked (ADR-0002 decision 7).
pub const PNG_ENCODER_FEATURES: &str = "encoder";

/// The feature set of the PNG decoder module: the decoder role, with the `png` reader.
pub const PNG_DECODER_FEATURES: &str = "decoder";

/// The path of the verifier module (`dist/verifier/verifier.wasm`, built from the generated `Tables.v1`) that
/// `make verifier` builds. `make rs-test` (and so `make fast-check`) builds it when it is missing or stale; the
/// tests never build it themselves.
///
/// # Errors
///
/// A message telling the developer to run `make verifier` when the file is missing.
pub fn verifier_module_path() -> Result<PathBuf, String> {
    let path = workspace_root()
        .join("dist")
        .join("verifier")
        .join("verifier.wasm");
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!(
            "cannot find {}; build it with `make verifier` (or run `make rs-test`, which builds it when missing)",
            path.display()
        ))
    }
}

/// The verifier module's bytes.
///
/// # Errors
///
/// As [`verifier_module_path`], or when the file cannot be read.
pub fn verifier_module_bytes() -> Result<Vec<u8>, String> {
    let path = verifier_module_path()?;
    std::fs::read(&path).map_err(|err| format!("cannot read {}: {err}", path.display()))
}

/// Runs a read-only cargo query from the workspace root (for example `tree`, which builds nothing) and returns its
/// standard output. The one place a test invokes cargo; no test builds a module this way.
///
/// # Errors
///
/// The query's standard error when cargo fails, or a message when cargo cannot start.
pub fn cargo(args: &[&str]) -> Result<String, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(workspace_root())
        .args(args)
        .output()
        .map_err(|err| format!("cannot start cargo: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Builds guest `package` for wasm32 with `flags` and `features` into `target_dir` and returns the path of its `.wasm`
/// file. Only [`build_all`] calls this, the build tool's job: a test never builds a guest, it reads one from
/// `dist/guests`. The nested run drops the inherited `CARGO_ENCODED_RUSTFLAGS`, so the module always gets `flags`.
///
/// # Errors
///
/// A message naming how to set up the target when the build fails, and the build's own stderr.
pub(crate) fn build_guest_wasm(
    package: &str,
    flags: &str,
    features: &str,
    target_dir: &Path,
) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.current_dir(workspace_root()).args([
        "build",
        "--release",
        "--locked",
        "--target",
        WASM_TARGET,
        "-p",
        package,
    ]);
    if !features.is_empty() {
        command.args(["--no-default-features", "--features", features]);
    }
    let output = command
        .arg("--target-dir")
        .arg(target_dir)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("RUSTFLAGS", flags)
        .output()
        .map_err(|err| format!("cannot start cargo: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "the module {package} did not build; set up the target with `{SETUP}`\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(target_dir
        .join(WASM_TARGET)
        .join("release")
        .join(format!("{}.wasm", package.replace('-', "_"))))
}
