//! Builds every guest test module into `dist/guests`, the one place their flags are applied. `make guests` and `make
//! rs-test` run it through `scripts/guests-build.sh` when the inputs changed; no test calls it.

use std::process::ExitCode;

fn main() -> ExitCode {
    match opencdr_testkit::build_all() {
        Ok(()) => {
            let dir = opencdr_testkit::guests_dir();
            eprintln!(
                "build-guests: built every guest module into {}",
                dir.display()
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("build-guests: {message}");
            ExitCode::FAILURE
        }
    }
}
