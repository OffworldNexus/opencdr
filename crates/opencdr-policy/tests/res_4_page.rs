//! RES-4 (page): the two committed reference pages are the model's rendering of their templates, byte for byte. A drifting
//! page fails this test, so `make rs-test` and `make fast-check` catch it without the ladder. Each page stays under the
//! 130-line charter and names neither a draft nor an unmeasured figure.

#[path = "common/page.rs"]
mod page;

use std::path::{Path, PathBuf};

type TestResult = Result<(), String>;

/// The pages: each template and the committed page it renders to.
const PAGES: [(&str, &str); 2] = [
    (
        "scripts/resources/page.md.tmpl",
        "docs/reference/resources.md",
    ),
    (
        "scripts/resources/model.md.tmpl",
        "docs/reference/resources-model.md",
    ),
];

/// The workspace root, two levels above this crate.
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

#[test]
fn res_4_the_committed_pages_are_the_models_rendering() -> TestResult {
    let root = workspace();
    for (template, committed) in PAGES {
        let rendered = page::render(&read(&root.join(template))?)?;
        if rendered != read(&root.join(committed))? {
            return Err(format!(
                "{committed} differs from the model's rendering of {template}: run `make budgets`"
            ));
        }
    }
    Ok(())
}

#[test]
fn res_4_each_page_is_under_the_charter_and_names_no_draft_or_unmeasured_figure() -> TestResult {
    let root = workspace();
    for (_, committed) in PAGES {
        let text = read(&root.join(committed))?;
        let lines = text.lines().count();
        if lines > 130 {
            return Err(format!(
                "{committed} is {lines} lines, over the 130-line charter"
            ));
        }
        let lower = text.to_lowercase();
        for word in ["unmeasured", "draft", "not yet measured"] {
            if lower.contains(word) {
                return Err(format!("{committed} says {word:?} for PNG"));
            }
        }
    }
    Ok(())
}
