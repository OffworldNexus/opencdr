//! The `Engine` class. `disarm` runs on the libuv thread pool and resolves a result; `disarmSync` runs on the calling
//! thread; `summarize` is the conformance driver's entry point. The host is built lazily, by the first call, on the
//! thread that runs it: creating an `Engine` never compiles a module on the JavaScript thread (DX 7). Every run is
//! guarded (SEC 1), and a usage error or an oversized input is decided before the input is copied (SEC 3).
//!
//! The policy arrives as JSON text, not as a napi value tree: napi would convert a nested JavaScript array recursively
//! before any cap could run, and `serde_json` refuses a document nested deeper than its own limit with an error instead.

use std::sync::{Arc, OnceLock};

use napi::bindgen_prelude::{AsyncTask, Buffer, Uint8Array};
use napi::{Env, Task};
use napi_derive::napi;
use opencdr::{Alternatives, Outcome, guarded, refuse_before_copy, too_large};
use serde_json::Value;

use crate::{convert, outcome};

/// The host of this engine: built once, by whichever call runs first; `Err` when the runtime cannot start.
type Cell = OnceLock<Result<opencdr::Engine, ()>>;

/// One engine per `new Engine()`. Its modules compile on the first disarm, so reuse it.
#[napi]
pub struct Engine {
    cell: Arc<Cell>,
}

#[napi]
impl Engine {
    /// Creates the engine. It does no work: the modules compile on the first disarm, on a pool thread.
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            cell: Arc::new(OnceLock::new()),
        }
    }

    /// Disarms `input` under the alternatives in `settings` (a JSON array with one object per alternative), on the
    /// libuv thread pool. Resolves with `{ json, bytes }`: the outcome as JSON in camelCase, and the output bytes (empty
    /// unless disarmed). The input is copied on the calling thread, after the policy and the size are checked.
    #[napi]
    pub fn disarm(&self, input: Uint8Array, settings: String) -> AsyncTask<DisarmTask> {
        AsyncTask::new(DisarmTask {
            cell: Arc::clone(&self.cell),
            plan: Some(plan(&input, &settings)),
        })
    }

    /// As `disarm`, on the calling thread. Blocks until the document is done.
    #[napi]
    pub fn disarm_sync(&self, input: Uint8Array, settings: String) -> DisarmOutcome {
        into_js(run(&self.cell, plan(&input, &settings)))
    }

    /// The conformance record of one call: `{ summary, bytes }`, the one-line summary the e2e gate compares and the output
    /// bytes (empty unless disarmed). The conformance driver's entry point.
    #[napi]
    pub fn summarize(&self, input: Uint8Array, settings: String) -> Summary {
        let outcome = run(&self.cell, plan(&input, &settings));
        let summary = outcome.summary();
        let bytes = match outcome {
            Outcome::Disarmed(done) => done.bytes,
            _ => Vec::new(),
        };
        Summary {
            summary,
            bytes: Buffer::from(bytes),
        }
    }
}

/// One disarmed call's JSON and bytes, as JavaScript receives them.
#[napi(object)]
pub struct DisarmOutcome {
    /// The outcome, as JSON in camelCase.
    pub json: String,
    /// The output bytes; empty unless the document was disarmed.
    pub bytes: Buffer,
}

/// The conformance record of one call (see `Engine::summarize`).
#[napi(object)]
pub struct Summary {
    /// The one-line summary and render.
    pub summary: String,
    /// The output bytes; empty unless the document was disarmed.
    pub bytes: Buffer,
}

/// The work of one `disarm`: the plan, run on a libuv thread.
pub struct DisarmTask {
    cell: Arc<Cell>,
    plan: Option<Plan>,
}

impl Task for DisarmTask {
    type Output = Outcome;
    type JsValue = DisarmOutcome;

    fn compute(&mut self) -> napi::Result<Self::Output> {
        let plan = self
            .plan
            .take()
            .ok_or_else(|| napi::Error::from_reason("the disarm was already run"))?;
        Ok(run(&self.cell, plan))
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        Ok(into_js(output))
    }
}

/// What a call will do, decided before the input is copied: a finished outcome (usage, or refused by size), or a list to
/// run with the copied input.
pub enum Plan {
    /// The outcome is known without running the host.
    Ready(Outcome),
    /// Disarm the copied input under the list.
    Run(Alternatives, Vec<u8>),
}

/// The plan of one call. The policy is parsed and read first, so a usage error precedes the size check; the size check
/// precedes the copy, so an oversized input for a single alternative is never copied.
fn plan(input: &[u8], settings: &str) -> Plan {
    let Ok(values) = serde_json::from_str::<Vec<Value>>(settings) else {
        return Plan::Ready(Outcome::from_usage(&too_large()));
    };
    let lists = match convert::alternatives(&values) {
        Ok(lists) => lists,
        Err(error) => return Plan::Ready(Outcome::from_usage(&error)),
    };
    let list = match convert::build(&lists) {
        Ok(list) => list,
        Err(error) => return Plan::Ready(Outcome::from_usage(&error)),
    };
    let length = u64::try_from(input.len()).unwrap_or(u64::MAX);
    if let Some(refusal) = refuse_before_copy(&list, length) {
        return Plan::Ready(refusal);
    }
    Plan::Run(list, input.to_vec())
}

/// Runs a plan. The host is built on first use; a host that cannot start is `internal-error`.
fn run(cell: &Cell, plan: Plan) -> Outcome {
    match plan {
        Plan::Ready(outcome) => outcome,
        Plan::Run(list, input) => {
            guarded(
                || match cell.get_or_init(|| opencdr::Engine::new().map_err(|_| ())) {
                    Ok(host) => Outcome::from_disarm(host.disarm(&input, &list)),
                    Err(()) => Outcome::internal(),
                },
            )
        }
    }
}

/// The JavaScript value of an outcome.
fn into_js(outcome: Outcome) -> DisarmOutcome {
    let (json, bytes) = outcome::split(outcome);
    DisarmOutcome {
        json: json.to_string(),
        bytes: Buffer::from(bytes),
    }
}
