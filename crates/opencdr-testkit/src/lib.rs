//! Test artifacts shared by the OpenCDR crates: the identify module built for wasm32 the way the WALL-2 gate builds
//! it, and the verifier module that `make verifier` produces. Every failure names what to do; nothing is
//! skipped silently. The crate has no dependency on the host or the policy.

use std::path::{Path, PathBuf};
use std::process::Command;

/// How to install the wasm32 target the builds need.
pub const SETUP: &str = "rustup target add wasm32-unknown-unknown";

/// The wasm target of the identify guest.
pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// The codegen flags of the identify module: `mvp` keeps bulk memory out of the codegen, and the stack and the one
/// memory are fixed at 256 KiB (`crates/opencdr-guest-identify/tests/wall_2_identify_wasm.rs`).
pub const WASM_FLAGS: &str = "-C target-cpu=mvp -C link-arg=-zstack-size=16384 \
    -C link-arg=--initial-memory=262144 -C link-arg=--max-memory=262144";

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

/// Builds the identify module for wasm32 into `target_dir` and returns the path of the `.wasm` file.
///
/// The build is a nested `cargo` run, so it is safe inside a `cargo test` only with its own target directory:
/// the outer run holds the lock of its own target directory, and a nested build into that same directory would
/// wait on it forever. Pass [`default_wasm_target_dir`] (or any directory that is not the outer target). The
/// nested run drops the inherited `CARGO_ENCODED_RUSTFLAGS`, which cargo ranks above `RUSTFLAGS`, so the module
/// always gets [`WASM_FLAGS`] on a CI runner too.
///
/// # Errors
///
/// A message naming how to set up the target when the build fails, and the build's own stderr.
pub fn build_identify_wasm(target_dir: &Path) -> Result<PathBuf, String> {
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
            "opencdr-guest-identify",
            "--target-dir",
        ])
        .arg(target_dir)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("RUSTFLAGS", WASM_FLAGS)
        .output()
        .map_err(|err| format!("cannot start cargo: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "the identify module did not build; set up the target with `{SETUP}`\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(target_dir
        .join(WASM_TARGET)
        .join("release")
        .join("opencdr_guest_identify.wasm"))
}

/// The identify module's bytes, built into `target_dir` first.
///
/// # Errors
///
/// As [`build_identify_wasm`], or when the built file cannot be read.
pub fn identify_wasm_bytes(target_dir: &Path) -> Result<Vec<u8>, String> {
    let path = build_identify_wasm(target_dir)?;
    std::fs::read(&path).map_err(|err| format!("cannot read {}: {err}", path.display()))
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
