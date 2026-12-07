//! The palette (design §2): the style of each role. Meaning is carried by words (`error[`, `why:`, `change:`), never by hue
//! alone. A plain run renders every role as nothing, so plain output has no escape byte by construction.

use anstyle::{AnsiColor, Style};

use super::colour::Mode;
use super::doc::Role;

/// The style of `role` in `mode`. Every role is unstyled in plain mode.
pub(crate) fn style(role: Role, mode: Mode) -> Style {
    match (mode, role) {
        (Mode::Plain, _) | (_, Role::Text) => Style::new(),
        (_, Role::Error) => Style::new().bold().fg_color(Some(AnsiColor::Red.into())),
        (_, Role::Key) => Style::new().bold(),
        (_, Role::Code) => Style::new().bold().underline(),
        (_, Role::Hint) => Style::new().dimmed(),
    }
}

/// `text` in the style of `role`: escape sequences around it when it is styled, the text alone when it is not.
pub(crate) fn paint(role: Role, mode: Mode, text: &str) -> String {
    let style = style(role, mode);
    if style == Style::new() {
        return text.to_owned();
    }
    format!("{style}{text}{style:#}")
}

/// The palette in one line, for the generated help: each role's word in its style, named.
pub(crate) fn legend() -> String {
    LEGEND
        .iter()
        .map(|(word, how)| format!("{word} {how}"))
        .collect::<Vec<String>>()
        .join(", ")
}

/// Each role the palette styles, its word and its description, in the order the help lists them.
const LEGEND: [(&str, &str); 4] = [
    ("error", "bold red"),
    ("key", "bold"),
    ("code", "bold underline"),
    ("hint", "dimmed"),
];
