//! WALL-2: the identify guest is a capability-free wasm module (ADR-0001 decision 7, design §4.2).
//!
//! The test builds the real `wasm32` module and asks `scripts/wasm_check.py --role identify` for its
//! verdict. The checker owns the identify rules (one import `opencdr.read`, exactly the exports
//! `memory` and `opencdr_identify`, no bulk, SIMD or atomic instruction); this test only requires
//! exit code 0 and `verdict=ok`, and prints the checker's output when that fails.
//!
//! Setup, once: `rustup target add wasm32-unknown-unknown`, and `uv` on `PATH`.

use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";
const SETUP: &str = "rustup target add wasm32-unknown-unknown";
/// `mvp` keeps bulk-memory out of the codegen: the default target enables it, and then the module
/// holds `memory.fill` (the zero-filled prefix buffer). The stack and memory limits make the one
/// memory a fixed, bounded region: 256 KiB, minimum and maximum equal.
const WASM_FLAGS: &str = "-C target-cpu=mvp -C link-arg=-zstack-size=16384 \
    -C link-arg=--initial-memory=262144 -C link-arg=--max-memory=262144";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn build(root: &Path, target_dir: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(root)
        .args([
            "build",
            "--release",
            "--locked",
            "--target",
            TARGET,
            "-p",
            "opencdr-guest-identify",
            "--target-dir",
        ])
        .arg(target_dir)
        .env("RUSTFLAGS", WASM_FLAGS)
        .output()
        .map_err(|err| format!("cannot start cargo: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "the identify module did not build; set up the target with `{SETUP}`\n{}",
            text(&output.stderr)
        ));
    }
    Ok(target_dir
        .join(TARGET)
        .join("release")
        .join("opencdr_guest_identify.wasm"))
}

#[test]
fn wall_2_identify_module_is_capability_free() -> Result<(), String> {
    let root = workspace_root();
    let target_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("identify-wasm");
    let module = build(&root, &target_dir)?;

    let output = Command::new("uv")
        .args(["run", "--no-project"])
        .arg(root.join("scripts").join("wasm_check.py"))
        .args(["--role", "identify"])
        .arg(&module)
        .output()
        .map_err(|err| format!("cannot run `uv` ({err}); install uv to run the wasm check"))?;
    let stdout = text(&output.stdout);
    if output.status.code() != Some(0) || !stdout.lines().any(|line| line == "verdict=ok") {
        return Err(format!(
            "the identify module is not capability-free (checker exit {:?}):\n{stdout}{}",
            output.status.code(),
            text(&output.stderr)
        ));
    }
    Ok(())
}
