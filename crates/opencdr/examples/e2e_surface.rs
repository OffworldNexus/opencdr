//! The Rust surface of `make e2e-hosts` (`scripts/e2e-hosts.sh`): one engine, every case of a manifest. Each line of the
//! manifest is `name|input|tokens`, where the tokens are `key=value` (the CLI's snake_case keys) with `--or` between
//! alternatives. The output bytes of a disarmed case are written to `<outdir>/<name>.bin`, and every case prints a block:
//! `=== <name>`, then the [`Outcome::summary`] the conformance script compares.
//!
//! Run as `cargo run -p opencdr --example e2e_surface -- <manifest> <outdir>`.

use std::process::ExitCode;

use opencdr::{Alternatives, Engine, Outcome, Policy, UsageError, guarded};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [manifest, outdir] = args.as_slice() else {
        eprintln!("usage: e2e_surface <manifest> <outdir>");
        return ExitCode::from(2);
    };
    let Ok(text) = std::fs::read_to_string(manifest) else {
        eprintln!("cannot read the manifest");
        return ExitCode::from(2);
    };
    let Ok(engine) = Engine::new() else {
        eprintln!("the host could not start");
        return ExitCode::FAILURE;
    };
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.splitn(3, '|');
        let (Some(name), Some(input), Some(tokens)) = (fields.next(), fields.next(), fields.next())
        else {
            eprintln!("a manifest line has three fields: name|input|tokens");
            return ExitCode::from(2);
        };
        let tokens: Vec<String> = tokens.split_whitespace().map(str::to_owned).collect();
        let outcome = match std::fs::read(input) {
            Ok(data) => run(&engine, &data, &tokens),
            Err(_) => {
                eprintln!("cannot read {name}");
                return ExitCode::FAILURE;
            }
        };
        if let Outcome::Disarmed(done) = &outcome {
            let path = format!("{outdir}/{name}.bin");
            if std::fs::write(&path, &done.bytes).is_err() {
                eprintln!("cannot write {name}");
                return ExitCode::FAILURE;
            }
        }
        println!("=== {name}\n{}", outcome.summary());
    }
    ExitCode::SUCCESS
}

/// One case: its policies read by the CLI's text path, then one disarm under the panic guard.
fn run(engine: &Engine, data: &[u8], tokens: &[String]) -> Outcome {
    let policies: Result<Vec<Policy>, UsageError> = split(tokens)
        .iter()
        .map(|pairs| {
            Policy::from_pairs(
                pairs
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            )
        })
        .collect();
    match policies.and_then(Alternatives::new) {
        Err(error) => Outcome::from_usage(&error),
        Ok(list) => guarded(|| Outcome::from_disarm(engine.disarm(data, &list))),
    }
}

/// The alternatives as `(key, value)` pairs, one list per alternative; `--or` starts the next.
fn split(tokens: &[String]) -> Vec<Vec<(String, String)>> {
    let mut lists: Vec<Vec<(String, String)>> = vec![Vec::new()];
    for token in tokens {
        if token == "--or" {
            lists.push(Vec::new());
            continue;
        }
        let (key, value) = token.split_once('=').unwrap_or((token.as_str(), ""));
        if let Some(list) = lists.last_mut() {
            list.push((key.to_owned(), value.to_owned()));
        }
    }
    lists
}
