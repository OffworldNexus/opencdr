//! WALL-2: the identify guest is a capability-free wasm module with a fixed shape (ADR-0001 decision 7, design §4.2).
//!
//! `scripts/wasm.sh` (`make guests`, `make wasm`) builds the module and owns its flags: `mvp` codegen, a 16 KiB shadow
//! stack and one memory fixed at 256 KiB (minimum and maximum both 256 KiB). This test reads `dist/guests/identify.wasm`
//! and never builds it: a nested cargo build inside a test waits on the outer run's lock forever. It asks
//! `scripts/wasm_check.py --role identify` for the verdict. The checker owns the identify rules (one import
//! `opencdr.read`, exactly the exports `memory` and `opencdr_identify`, no bulk, SIMD or atomic instruction, a memory of
//! at most 1 MiB). This test requires exit code 0, `verdict=ok`, and the fixed memory: the checker reports the minimum
//! and the maximum in bytes, and both must be 262144. The stack size and the codegen flag are not in the checker's output
//! and are not asserted here.
//!
//! Setup, once: `rustup target add wasm32-unknown-unknown`, and `uv` on `PATH`.

use std::process::Command;

/// The one memory of the identify module, in bytes: `scripts/wasm.sh` links it with `--initial-memory` and
/// `--max-memory` both set to this value.
const FIXED_MEMORY_BYTES: u32 = 262_144;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn wall_2_identify_module_is_capability_free_and_fixed_memory() -> Result<(), String> {
    let root = opencdr_testkit::workspace_root();
    let module = opencdr_testkit::guest_path(opencdr_testkit::Guest::Identify);
    // The module is read from dist/guests, which `make guests` builds: a missing file names that command.
    opencdr_testkit::guest_bytes(opencdr_testkit::Guest::Identify)?;

    let output = Command::new("uv")
        .args(["run", "--no-project"])
        .arg(root.join("scripts").join("wasm_check.py"))
        .args(["--role", "identify"])
        .arg(&module)
        .output()
        .map_err(|err| format!("cannot run `uv` ({err}); install uv to run the wasm check"))?;
    let stdout = text(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let fixed_min = format!("memory_min_bytes={FIXED_MEMORY_BYTES}");
    let fixed_max = format!("memory_max_bytes={FIXED_MEMORY_BYTES}");
    let fixed_memory = lines.contains(&fixed_min.as_str()) && lines.contains(&fixed_max.as_str());
    if output.status.code() != Some(0) || !lines.contains(&"verdict=ok") || !fixed_memory {
        return Err(format!(
            "the identify module is not capability-free or is not the fixed-memory module that scripts/wasm.sh builds \
             (checker exit {:?}; `make guests` rebuilds it):\n{stdout}{}",
            output.status.code(),
            text(&output.stderr)
        ));
    }
    Ok(())
}
