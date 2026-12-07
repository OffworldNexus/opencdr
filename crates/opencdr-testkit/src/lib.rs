//! Test artefacts shared by the OpenCDR crates: the guest modules the tests load from `dist/guests` (built once, outside
//! the tests, by `scripts/wasm.sh`, which owns their build flags), the verifier module that `make verifier` produces, the
//! valid-IR generator ([`ir_gen`]), the independent PNG reader ([`oracle`], which owns the one pin of `png`), the PNG and
//! EXIF writers the fixtures use ([`pngs`], [`exif`]). Every failure names what to do; nothing is skipped silently. The
//! crate has no dependency on the host or the policy, and no guest crate depends on it.

pub mod artefacts;
pub mod exif;
pub mod ir_gen;
pub mod oracle;
pub mod pngs;
pub mod tiff;
pub mod tiff_oracle;
pub mod webp;
pub mod webp_fidelity;
pub mod webp_oracle;

pub use artefacts::{GUESTS_DIR, Guest, guest_bytes, guest_path, guests_dir, workspace_root};

/// The independent PNG reader the tests and the fuzz targets decode with. Re-exported so a caller names one pin.
pub use png;

use std::path::PathBuf;
use std::process::Command;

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
