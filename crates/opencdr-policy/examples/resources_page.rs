//! Prints the resource reference page, `docs/reference/resources.md`, rendered from the resource model (ADR-0003
//! decision 10; RES-4). The one argument is the template, `scripts/resources/page.md.tmpl`; any other argument list is a
//! usage error (exit 2). Nothing is read from the environment. The rendering is `tests/common/page.rs`, shared with the
//! test that checks the committed page.
//!
//! Run: `cargo run -q -p opencdr-policy --example resources_page -- scripts/resources/page.md.tmpl`

use std::io::Write;
use std::process::ExitCode;

#[path = "../tests/common/page.rs"]
mod page;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [template] = args.as_slice() else {
        eprintln!("usage: resources_page TEMPLATE");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(template) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("resources_page: cannot read the template {template}: {error}");
            return ExitCode::FAILURE;
        }
    };
    match page::render(&text) {
        Ok(rendered) => {
            let mut out = std::io::stdout().lock();
            if out.write_all(rendered.as_bytes()).is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("resources_page: {error}");
            ExitCode::FAILURE
        }
    }
}
