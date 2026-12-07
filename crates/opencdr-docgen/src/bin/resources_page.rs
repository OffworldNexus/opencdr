//! Prints one generated reference page, rendered from the resource model: `resources_page TEMPLATE`. The one argument is
//! the template, `scripts/resources/page.md.tmpl` or `scripts/resources/model.md.tmpl`; the output is the page that
//! template renders to, byte for byte. Any other argument list is a usage error (exit 2). Nothing is read from the
//! environment.
//!
//! Run: `cargo run -q -p opencdr-docgen --bin resources_page -- scripts/resources/page.md.tmpl`

use std::io::Write;
use std::process::ExitCode;

use render::render;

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
    match render(&text) {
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
