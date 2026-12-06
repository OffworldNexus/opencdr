//! Test artifacts shared by the OpenCDR crates: the guest modules built for wasm32 the way the gates build them (one
//! generic builder, [`build_guest_wasm`], with the flags each module needs), the verifier module that `make verifier`
//! produces, the valid-IR generator ([`ir_gen`]) and the independent PNG reader ([`oracle`], which owns the one pin of
//! `png`). Every failure names what to do; nothing is skipped silently. The crate has no dependency on the host or
//! the policy, and no guest crate depends on it.

pub mod ir_gen;
pub mod oracle;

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

/// The workspace root, from this crate's manifest directory.
#[must_use]
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// A target directory for the nested wasm build that a test can use when it has no `CARGO_TARGET_TMPDIR`.
#[must_use]
pub fn default_wasm_target_dir() -> PathBuf {
    workspace_root().join("target").join("opencdr-testkit-wasm")
}

/// Builds guest `package` for wasm32 with `flags` into `target_dir` and returns the path of its `.wasm` file. The
/// file name is the package name with `-` replaced by `_`, as cargo writes a cdylib.
///
/// The build is a nested `cargo` run, so it is safe inside a `cargo test` only with its own target directory: the
/// outer run holds the lock of its own target directory, and a nested build into that same directory would wait on
/// it forever. Pass [`default_wasm_target_dir`] (or any directory that is not the outer target). The nested run
/// drops the inherited `CARGO_ENCODED_RUSTFLAGS`, which cargo ranks above `RUSTFLAGS`, so the module always gets
/// `flags` on a CI runner too.
///
/// # Errors
///
/// A message naming how to set up the target when the build fails, and the build's own stderr.
pub fn build_guest_wasm(package: &str, flags: &str, target_dir: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(workspace_root())
        .args([
            "build",
            "--release",
            "--locked",
            "--target",
            WASM_TARGET,
            "-p",
            package,
            "--target-dir",
        ])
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

/// The bytes of guest `package`, built by [`build_guest_wasm`] into `target_dir` first.
///
/// # Errors
///
/// As [`build_guest_wasm`], or when the built file cannot be read.
pub fn guest_wasm_bytes(package: &str, flags: &str, target_dir: &Path) -> Result<Vec<u8>, String> {
    let path = build_guest_wasm(package, flags, target_dir)?;
    std::fs::read(&path).map_err(|err| format!("cannot read {}: {err}", path.display()))
}

/// Builds the identify module for wasm32 into `target_dir` and returns the path of the `.wasm` file.
///
/// # Errors
///
/// As [`build_guest_wasm`], for `opencdr-guest-identify` with [`WASM_FLAGS`].
pub fn build_identify_wasm(target_dir: &Path) -> Result<PathBuf, String> {
    build_guest_wasm("opencdr-guest-identify", WASM_FLAGS, target_dir)
}

/// The identify module's bytes, built into `target_dir` first.
///
/// # Errors
///
/// As [`build_identify_wasm`], or when the built file cannot be read.
pub fn identify_wasm_bytes(target_dir: &Path) -> Result<Vec<u8>, String> {
    guest_wasm_bytes("opencdr-guest-identify", WASM_FLAGS, target_dir)
}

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
