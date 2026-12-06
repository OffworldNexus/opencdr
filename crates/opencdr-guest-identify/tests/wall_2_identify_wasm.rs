//! WALL-2: the identify guest is a capability-free wasm module (ADR-0001 decision 7, design §4.2).
//!
//! The test builds the real `wasm32` module (through `opencdr-testkit`, the one builder every crate shares) and
//! asks `scripts/wasm_check.py --role identify` for its verdict. The checker owns the identify rules (one import
//! `opencdr.read`, exactly the exports `memory` and `opencdr_identify`, no bulk, SIMD or atomic instruction); this
//! test only requires exit code 0 and `verdict=ok`, and prints the checker's output when that fails.
//!
//! Setup, once: `rustup target add wasm32-unknown-unknown`, and `uv` on `PATH`.

use std::process::Command;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn wall_2_identify_module_is_capability_free() -> Result<(), String> {
    let root = opencdr_testkit::workspace_root();
    let module = opencdr_testkit::guest_path(opencdr_testkit::Guest::Identify);
    // The module is read from dist/guests, which `make rs-test` builds: a missing file names that command.
    opencdr_testkit::guest_bytes(opencdr_testkit::Guest::Identify)?;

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
