//! The palette (design §2): the style of each role. Meaning is carried by words (`error[`, `why:`, `change:`), never by hue
//! alone. A plain run renders every role as nothing, so plain output has no escape byte by construction.

use anstyle::{AnsiColor, Style};

use super::colour::Mode;
use super::doc::{Role, Text};

/// The style of `role` in `mode`. Every role is unstyled in plain mode.
pub(crate) fn style(role: Role, mode: Mode) -> Style {
    match (mode, role) {
        (Mode::Plain, _) | (_, Role::Text) => Style::new(),
        (_, Role::Error) => Style::new().bold().fg_color(Some(AnsiColor::Red.into())),
        (_, Role::Ok) => Style::new().fg_color(Some(AnsiColor::Green.into())),
        (_, Role::Note) => Style::new().fg_color(Some(AnsiColor::Cyan.into())),
        (_, Role::Key) => Style::new().bold(),
        (_, Role::Code) => Style::new().bold().underline(),
        (_, Role::Number) => Style::new().fg_color(Some(AnsiColor::Magenta.into())),
        (_, Role::Hint) => Style::new().dimmed(),
    }
}

/// `text` in the style of `role`: the style's escape sequence before it and its reset after it when it is styled, the
/// text alone when it is not. Each escape closes inside its own span, so no style outlives the span it styles.
pub(crate) fn paint(role: Role, mode: Mode, text: &str) -> String {
    let style = style(role, mode);
    if style == Style::new() {
        return text.to_owned();
    }
    let mut painted = style.render().to_string();
    painted.push_str(text);
    painted.push_str(&style.render_reset().to_string());
    painted
}

/// Each role the palette styles, its word and how it looks, in the order the help lists them.
pub(crate) const LEGEND: [(Role, &str, &str); 7] = [
    (Role::Error, "error", "bold red"),
    (Role::Ok, "ok", "green"),
    (Role::Note, "note", "cyan"),
    (Role::Key, "key", "bold"),
    (Role::Code, "code", "bold underline"),
    (Role::Number, "number", "magenta"),
    (Role::Hint, "hint", "dimmed"),
];

/// The legend in one plain line, for the `--color` help: each word, then how it looks.
#[must_use]
pub(crate) fn legend() -> String {
    let mut text = Text::default();
    for (index, (role, word, how)) in LEGEND.iter().enumerate() {
        if index > 0 {
            text = text.then(Role::Text, ", ");
        }
        text = text.and(
            Text::of(*role, *word)
                .then(Role::Text, " ")
                .then(Role::Text, *how),
        );
    }
    text.paint(Mode::Plain)
}
