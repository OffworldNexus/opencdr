//! The colour of the CLI's text on one stream. Colour is never written into a pipe or a file: a [`Style`] is built per
//! stream, from whether that stream is a terminal (`streams::Env::style`).

/// Whether text written to one stream may carry colour escape codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    colour: bool,
}

impl Style {
    /// A style with colour on or off.
    #[must_use]
    pub const fn new(colour: bool) -> Self {
        Self { colour }
    }

    /// The `error[...]` tag of a rejection or usage error in bold red, when colour is on. Other text is unchanged.
    #[must_use]
    pub fn error(self, text: &str) -> String {
        match text.split_once(']') {
            Some((tag, rest)) if self.colour && tag.starts_with("error[") => {
                format!("\u{1b}[1;31m{tag}]\u{1b}[0m{rest}")
            }
            _ => text.to_owned(),
        }
    }
}
