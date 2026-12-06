//! The notes a successful run reports beyond its bytes. They are typed here and worded here once, so every surface that
//! prints them says the same thing. A note names a setting or a count, never input bytes.

use core::fmt;

use opencdr_host::Disarmed;
use opencdr_policy::{ReportName, colour_name};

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
    /// The encoder that wrote the output, as its pinned name and version.
    Encoder {
        /// The encoder's name.
        name: String,
        /// The encoder's pinned version.
        version: String,
    },
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Matched { position, name } => {
                write!(f, "note[matched]: alternative {position} ({name})")
            }
            Self::Fitted { pages } => {
                let sizes: Vec<String> = pages
                    .iter()
                    .map(|(width, height)| format!("{width}x{height}"))
                    .collect();
                write!(
                    f,
                    "note[fitted]: a page was fitted to its box; written at {}",
                    sizes.join(", ")
                )
            }
            Self::Background => f.write_str(
                "note[background]: transparent pixels were composited onto the background",
            ),
            Self::Colour {
                source,
                target,
                assumed,
                tone,
                gamut,
            } => {
                let head = match (source, assumed) {
                    (Some(source), true) => format!(
                        "note[color]: no colour description; read as {}, written as {}",
                        spelled(source),
                        spelled(target)
                    ),
                    (Some(source), false) => format!(
                        "note[color]: converted {} to {}",
                        spelled(source),
                        spelled(target)
                    ),
                    (None, _) => format!(
                        "note[color]: pages differ in colour; written as {}",
                        spelled(target)
                    ),
                };
                f.write_str(&head)?;
                if let Some(tone) = tone {
                    write!(f, ", tone mapped with {tone}")?;
                }
                if let Some(gamut) = gamut {
                    write!(f, ", gamut mapped with {gamut}")?;
                }
                Ok(())
            }
            Self::MetadataDropped { count } => write!(
                f,
                "note[metadata]: {count} metadata field(s) dropped (not plain text)"
            ),
            Self::Encoder { name, version } => write!(f, "note[encoder]: {name} {version}"),
        }
    }
}

/// The notes of a disarmed document, in the order they are reported. `alternatives` is the length of the list the run
/// was given: `Matched` is reported only for a list of more than one.
#[must_use]
pub fn notes(done: &Disarmed, alternatives: usize) -> Vec<Note> {
    let mut notes = Vec::new();
    if alternatives > 1 {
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
    notes.push(Note::Encoder {
        name: done.encoder.name.clone(),
        version: done.encoder.version.clone(),
    });
    notes
}

/// The spelling of a colour space in prose: `sRGB`, `Display P3`; any other name as the policy spells it.
fn spelled(name: &str) -> &str {
    match name {
        "srgb" => "sRGB",
        "display-p3" => "Display P3",
        other => other,
    }
}
