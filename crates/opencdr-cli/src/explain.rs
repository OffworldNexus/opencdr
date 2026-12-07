//! The messages of the library's errors (design §1 and R8). Each one is built from the typed accessors of its error, so the
//! CLI never parses the text a library formats, and the wording stays with its owner. The rejection of a run reads as
//! `Rejected::render()` does, line for line (R6); a policy usage error is the one line the policy's `body` gives (the
//! bindings' line, e2e-hosts).

use opencdr::{Code, Reason, Rejected, UsageError};
use opencdr_policy_file::FileError;

use crate::args::usage;
use crate::render::{Label, Level, Message, Role, Row, Text};

/// A rejection of a run: its code, what happened, the limit that explains it and the change that fixes it. A
/// `no-alternative-accepted` lists each alternative's refusal with its own change.
///
/// A `usage` rejection (a policy list the engine refused) is not reachable from the CLI, which validates every list
/// before the engine sees it. It is still answered with its own wording and no change, which a unit test pins.
#[must_use]
pub(crate) fn rejected(rejected: &Rejected) -> Message {
    let code = rejected.code();
    let message = Message::new(Level::Error, code.to_string(), Text::plain(rejected.what()));
    if code == Code::Usage {
        return message;
    }
    if code == Code::NoAlternativeAccepted {
        return rejected.reasons().iter().fold(message, |message, reason| {
            message.nested(reason_head(reason), reason_rows(reason))
        });
    }
    let message = match rejected.why() {
        Some(why) => message.row(Label::WHY, Text::plain(why)),
        None => message,
    };
    message.row(Label::CHANGE, Text::plain(rejected.change()))
}

/// A policy error: one line, as the bindings print it (`error[usage]: what (notes); did you mean …?; valid: …`). The
/// text is the policy's own `body`, so the CLI's line equals every binding's line byte for byte (e2e-hosts).
#[must_use]
pub(crate) fn usage_error(error: &UsageError) -> Message {
    usage(error.body())
}

/// A policy file's error: a file error names what is wrong with the file, its key and its change; a policy error inside
/// the file is the usage error of that policy.
#[must_use]
pub(crate) fn file_error(error: &FileError) -> Message {
    if let FileError::Usage(inner) = error {
        return usage_error(inner);
    }
    let mut message = usage(error.what());
    if let Some(key) = error.key() {
        message = message.row(Label::KEY, Text::plain(key));
    }
    if let Some(change) = error.change() {
        message = message.row(Label::CHANGE, Text::plain(change));
    }
    message
}

/// The head of one alternative's refusal: its position, name, code and what happened, then its limit in parentheses.
fn reason_head(reason: &Reason) -> Text {
    let head = Text::plain(format!(
        "{} {}: {}: {}",
        reason.position(),
        reason.name(),
        reason.code(),
        reason.what()
    ));
    match reason.why() {
        Some(why) => head.then(Role::Text, format!(" ({why})")),
        None => head,
    }
}

/// The rows under one alternative's refusal: its change.
fn reason_rows(reason: &Reason) -> Vec<Row> {
    vec![Row::new(
        Some(Label::CHANGE),
        Text::plain(reason.change().to_owned()),
    )]
}

#[cfg(test)]
mod tests {
    use opencdr::{Alternatives, Rejected};

    use super::rejected;
    use crate::render::Mode;

    /// The `usage` rejection of an engine that refuses a list: its own wording, no rows. The CLI validates every list
    /// first, so this is reached only through a library change; the branch must still answer it.
    #[test]
    fn dx_2_a_usage_rejection_keeps_its_wording_and_names_no_change() {
        let Some(error) = Alternatives::new(Vec::new()).err() else {
            panic!("an empty list is refused")
        };
        let message = rejected(&Rejected::usage(&error));
        assert_eq!(
            message.head().paint(Mode::Plain),
            "error[usage]: a policy list that is not valid"
        );
        assert!(message.rows().is_empty());
    }
}
