//! The colour decision (design §3): a pure function of the `--color` choice, the environment and whether the stream is a
//! terminal, run once per stream. A stream that is not a terminal is never coloured, whatever is asked (pipe-safe, Q1),
//! so a pipe or a file never receives an escape sequence.

use crate::streams::Env;

/// The value of the global `--color` option. `auto` when none is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ColorChoice {
    /// Colour on a terminal unless the environment says otherwise.
    #[default]
    Auto,
    /// Colour on a terminal, whatever the environment says.
    Always,
    /// No colour anywhere.
    Never,
}

impl ColorChoice {
    /// The values `--color` takes, in the order the help names them.
    pub(crate) const NAMES: [&'static str; 3] = ["auto", "always", "never"];

    /// The choice a value spells, when it is one of [`ColorChoice::NAMES`].
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            _ => None,
        }
    }
}

/// Whether a stream's text carries colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Styled spans carry their escape sequences.
    Styled,
    /// No escape sequence at all.
    Plain,
}

/// How one stream prints: its mode, and its terminal width (`None` for a pipe or an unknown width: never wrapped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    /// The mode the stream prints in.
    pub(crate) mode: Mode,
    /// The columns a line may take, when the stream is a terminal of known width.
    pub(crate) width: Option<u16>,
}

impl Look {
    /// The look of one stream. The width counts only for a terminal: a pipe never wraps.
    #[must_use]
    pub(crate) fn of(choice: ColorChoice, env: Env, is_terminal: bool, width: Option<u16>) -> Self {
        Self {
            mode: mode(choice, env, is_terminal),
            width: if is_terminal { width } else { None },
        }
    }
}

/// The mode of one stream. A stream that is not a terminal is plain. On a terminal, `never` is plain and `always` is
/// styled; under `auto` the first rule that matches wins: `NO_COLOR`, `CLICOLOR_FORCE`, `CLICOLOR=0`, `TERM=dumb`.
#[must_use]
pub(crate) const fn mode(choice: ColorChoice, env: Env, is_terminal: bool) -> Mode {
    if !is_terminal {
        return Mode::Plain;
    }
    match choice {
        ColorChoice::Always => Mode::Styled,
        ColorChoice::Never => Mode::Plain,
        ColorChoice::Auto => auto(env),
    }
}

/// The mode of a terminal under `auto`: the environment's first matching rule decides.
const fn auto(env: Env) -> Mode {
    if env.no_color {
        Mode::Plain
    } else if env.clicolor_force {
        Mode::Styled
    } else if env.clicolor_off || env.term_dumb {
        Mode::Plain
    } else {
        Mode::Styled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Env = Env {
        no_color: false,
        term_dumb: false,
        clicolor_force: false,
        clicolor_off: false,
    };

    /// Every row of the precedence table of design §3, each with the terminal it is asked on.
    #[test]
    fn dx_3_the_colour_decision_follows_the_precedence_of_the_design() {
        let no_color = Env {
            no_color: true,
            ..NONE
        };
        let force = Env {
            clicolor_force: true,
            ..NONE
        };
        let off = Env {
            clicolor_off: true,
            ..NONE
        };
        let dumb = Env {
            term_dumb: true,
            ..NONE
        };
        let rows: [(ColorChoice, Env, bool, Mode); 13] = [
            (ColorChoice::Always, NONE, false, Mode::Plain),
            (ColorChoice::Always, force, false, Mode::Plain),
            (ColorChoice::Auto, NONE, false, Mode::Plain),
            (ColorChoice::Never, NONE, true, Mode::Plain),
            (ColorChoice::Always, NONE, true, Mode::Styled),
            (ColorChoice::Always, no_color, true, Mode::Styled),
            (ColorChoice::Auto, NONE, true, Mode::Styled),
            (ColorChoice::Auto, no_color, true, Mode::Plain),
            (
                ColorChoice::Auto,
                Env {
                    no_color: true,
                    clicolor_force: true,
                    ..NONE
                },
                true,
                Mode::Plain,
            ),
            (
                ColorChoice::Auto,
                Env {
                    clicolor_force: true,
                    clicolor_off: true,
                    ..NONE
                },
                true,
                Mode::Styled,
            ),
            (ColorChoice::Auto, off, true, Mode::Plain),
            (ColorChoice::Auto, dumb, true, Mode::Plain),
            (
                ColorChoice::Auto,
                Env {
                    clicolor_force: true,
                    term_dumb: true,
                    ..NONE
                },
                true,
                Mode::Styled,
            ),
        ];
        for (choice, env, terminal, expected) in rows {
            assert_eq!(
                mode(choice, env, terminal),
                expected,
                "{choice:?} {env:?} terminal {terminal}"
            );
        }
    }

    /// A pipe has no width: a line in a pipe is never wrapped, whatever width the injected terminal claims.
    #[test]
    fn dx_3_a_pipe_gets_no_width_and_no_colour() {
        let look = Look::of(ColorChoice::Always, NONE, false, Some(80));
        assert_eq!(look.mode, Mode::Plain);
        assert_eq!(look.width, None);
    }
}
