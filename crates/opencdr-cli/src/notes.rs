//! The note lines a successful run prints on standard error: what it did beyond writing the bytes. Notes are never
//! coloured and never carry input bytes; each names a setting or a count.

use opencdr::{Disarmed, ReportName, colour_name};

/// The note lines of a run that disarmed. `several` is whether the list held more than one alternative.
#[must_use]
pub fn lines(done: &Disarmed, several: bool, external_metadata: bool) -> Vec<String> {
    let mut lines = Vec::new();
    if several {
        lines.push(format!(
            "note[matched]: alternative {} ({})",
            done.matched.position(),
            done.matched.name()
        ));
    }
    if done.fitted {
        lines.push(fitted_line(done));
    }
    if done.background_applied {
        lines.push(
            "note[background]: transparent pixels were composited onto the background".to_owned(),
        );
    }
    if let Some(line) = colour_line(done) {
        lines.push(line);
    }
    if done.metadata_dropped > 0 {
        lines.push(format!(
            "note[metadata]: {} metadata field(s) dropped (not plain text)",
            done.metadata_dropped
        ));
    }
    if external_metadata {
        lines.push(
            "note[metadata]: the fields are not written: this build does not produce external metadata yet"
                .to_owned(),
        );
    }
    lines.push(format!(
        "note[encoder]: {} {}",
        done.encoder.name, done.encoder.version
    ));
    lines
}

/// The size each page was written at: the fit the decoder reported (its own account).
fn fitted_line(done: &Disarmed) -> String {
    let sizes: Vec<String> = done
        .pages
        .iter()
        .map(|page| format!("{}x{}", page.width, page.height))
        .collect();
    format!(
        "note[fitted]: a page was fitted to its box; written at {}",
        sizes.join(", ")
    )
}

/// The colour line, unless the source declared exactly the target and nothing was converted. Each clause appears only
/// when its fact is set; an untagged input and pages that differ are said.
fn colour_line(done: &Disarmed) -> Option<String> {
    let target = colour_name(done.color_space);
    let source = done.source_color_space.and_then(|source| source.name());
    let tone = done.tone_mapping_applied.and_then(|mapping| mapping.name());
    let gamut = done.gamut_mapping_applied.and_then(|gamut| gamut.name());
    if source == Some(target) && !done.source_color_assumed && tone.is_none() && gamut.is_none() {
        return None;
    }
    let mut line = if done.source_color_assumed {
        format!(
            "note[color]: the input has no colour information; read as sRGB, written as {target}"
        )
    } else {
        match source {
            Some(source) => format!("note[color]: decoder reports {source} to {target}"),
            None => format!("note[color]: the pages differ in colour; written as {target}"),
        }
    };
    if let Some(tone) = tone {
        line.push_str(&format!(", tone mapped with {tone}"));
    }
    if let Some(gamut) = gamut {
        line.push_str(&format!(", gamut mapped with {gamut}"));
    }
    Some(line)
}
