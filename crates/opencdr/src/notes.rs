//! The notes a successful run reports beyond its bytes. They are typed here and worded here once, so every surface that
//! prints them says the same thing. A note names a setting or a count, never input bytes.

use core::fmt;

use opencdr_host::Disarmed;
use opencdr_policy::{Alternatives, ReportName, colour_name};

/// One note of a disarmed document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The alternative that matched. Reported only by a list of more than one alternative.
    Matched {
        /// Its 1-based position.
        position: u8,
        /// Its effective name.
        name: String,
    },
    /// Some page was fitted into its box: the sizes written, one per page.
    Fitted {
        /// The written `(width, height)` of each page.
        pages: Vec<(u32, u32)>,
    },
    /// Transparent pixels were composited onto the background.
    Background,
    /// The colour the input was read as is not the output's, or a tone or gamut mapping was applied.
    Colour {
        /// The source colour as the decoder reports it; `None` when the pages differ.
        source: Option<&'static str>,
        /// The output's colour space.
        target: &'static str,
        /// Whether the input had no colour description and was read as sRGB.
        assumed: bool,
        /// The tone mapping applied to HDR input, if any.
        tone: Option<&'static str>,
        /// The gamut mapping applied, if any.
        gamut: Option<&'static str>,
    },
    /// Metadata fields the decoder dropped because their value was not plain text.
    MetadataDropped {
        /// The number of fields.
        count: u8,
    },
    /// The output was defaulted: the preferred output is not offered in this build, so the run wrote `chosen`.
    DefaultOutput {
        /// The output written, by its name.
        chosen: &'static str,
        /// The preferred output this build does not offer, by its name.
        preferred: &'static str,
    },
    /// The encoder that wrote the output, as its pinned name and version.
    Encoder {
        /// The encoder's name.
        name: String,
        /// The encoder's pinned version.
        version: String,
    },
}

impl Note {
    /// The code of the note: the word in its brackets (`note[fitted]`). The codes are stable, so a script can match them.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Matched { .. } => "matched",
            Self::Fitted { .. } => "fitted",
            Self::Background => "background",
            Self::Colour { .. } => "color",
            Self::MetadataDropped { .. } => "metadata",
            Self::DefaultOutput { .. } => "output",
            Self::Encoder { .. } => "encoder",
        }
    }

    /// What the note says, after the `: ` that follows its code.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Matched { position, name } => format!("alternative {position} ({name})"),
            Self::Fitted { pages } => {
                let sizes: Vec<String> = pages
                    .iter()
                    .map(|(width, height)| format!("{width}x{height}"))
                    .collect();
                format!(
                    "a page was fitted to its box; written at {}",
                    sizes.join(", ")
                )
            }
            Self::Background => "transparent pixels were composited onto the background".to_owned(),
            Self::Colour {
                source,
                target,
                assumed,
                tone,
                gamut,
            } => {
                let mut text = match (source, assumed) {
                    (Some(source), true) => format!(
                        "no colour description; read as {}, written as {}",
                        spelled(source),
                        spelled(target)
                    ),
                    (Some(source), false) => {
                        format!("converted {} to {}", spelled(source), spelled(target))
                    }
                    (None, _) => format!("pages differ in colour; written as {}", spelled(target)),
                };
                if let Some(tone) = tone {
                    text.push_str(", tone mapped with ");
                    text.push_str(tone);
                }
                if let Some(gamut) = gamut {
                    text.push_str(", gamut mapped with ");
                    text.push_str(gamut);
                }
                text
            }
            Self::MetadataDropped { count } => {
                format!("{count} metadata field(s) dropped (not plain text)")
            }
            Self::DefaultOutput { chosen, preferred } => format!(
                "default output format: {chosen} ({preferred} is not offered in this build)"
            ),
            Self::Encoder { name, version } => format!("{name} {version}"),
        }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "note[{}]: {}", self.code(), self.text())
    }
}

/// The notes of a disarmed document, in the order they are reported. `alternatives` is the list the run was given:
/// `Matched` is reported only for a list of more than one, and `DefaultOutput` reads the matched alternative's policy.
#[must_use]
pub fn notes(done: &Disarmed, alternatives: &Alternatives) -> Vec<Note> {
    let mut notes = Vec::new();
    if alternatives.as_slice().len() > 1 {
        notes.push(Note::Matched {
            position: done.matched.position(),
            name: done.matched.name().to_owned(),
        });
    }
    if done.fitted {
        notes.push(Note::Fitted {
            pages: done
                .pages
                .iter()
                .map(|page| (page.width, page.height))
                .collect(),
        });
    }
    if done.background_applied {
        notes.push(Note::Background);
    }
    let source = done.source_color_space.and_then(|source| source.name());
    let target = colour_name(done.color_space);
    let tone = done.tone_mapping_applied.and_then(|mapping| mapping.name());
    let gamut = done.gamut_mapping_applied.and_then(|gamut| gamut.name());
    if source != Some(target) || tone.is_some() || gamut.is_some() {
        notes.push(Note::Colour {
            source,
            target,
            assumed: done.source_color_assumed,
            tone,
            gamut,
        });
    }
    if done.metadata_dropped > 0 {
        notes.push(Note::MetadataDropped {
            count: done.metadata_dropped,
        });
    }
    if let Some(note) = default_output(done, alternatives) {
        notes.push(note);
    }
    notes.push(Note::Encoder {
        name: done.encoder.name.clone(),
        version: done.encoder.version.clone(),
    });
    notes
}

/// The output note of the matched alternative, when its output was defaulted away from the preferred one.
fn default_output(done: &Disarmed, alternatives: &Alternatives) -> Option<Note> {
    let policy = alternatives
        .iter()
        .find(|alternative| alternative.position() == done.matched.position())?
        .policy();
    let preferred = policy.unoffered_preference()?;
    Some(Note::DefaultOutput {
        chosen: policy.output_format().name(),
        preferred: preferred.name(),
    })
}

/// The spelling of a colour space in prose: `sRGB`, `Display P3`; any other name as the policy spells it.
fn spelled(name: &str) -> &str {
    match name {
        "srgb" => "sRGB",
        "display-p3" => "Display P3",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One note of every kind, in the order `notes` reports them.
    fn every_note() -> Vec<Note> {
        vec![
            Note::Matched {
                position: 2,
                name: "wide".to_owned(),
            },
            Note::Fitted {
                pages: vec![(8, 6)],
            },
            Note::Background,
            Note::Colour {
                source: Some("display-p3"),
                target: "srgb",
                assumed: false,
                tone: None,
                gamut: Some("clip"),
            },
            Note::MetadataDropped { count: 2 },
            Note::DefaultOutput {
                chosen: "png",
                preferred: "webp",
            },
            Note::Encoder {
                name: "png-inhouse".to_owned(),
                version: "0.1.0".to_owned(),
            },
        ]
    }

    /// Every note's display line, word for word, against literal lines: the code in brackets and the text after it. A
    /// change to any note's words or codes changes one of these lines and fails here.
    #[test]
    fn dx_4_the_note_text_keeps_its_wording() {
        let lines: Vec<String> = every_note().iter().map(Note::to_string).collect();
        assert_eq!(
            lines,
            [
                "note[matched]: alternative 2 (wide)",
                "note[fitted]: a page was fitted to its box; written at 8x6",
                "note[background]: transparent pixels were composited onto the background",
                "note[color]: converted Display P3 to sRGB, gamut mapped with clip",
                "note[metadata]: 2 metadata field(s) dropped (not plain text)",
                "note[output]: default output format: png (webp is not offered in this build)",
                "note[encoder]: png-inhouse 0.1.0",
            ]
        );
    }
}
