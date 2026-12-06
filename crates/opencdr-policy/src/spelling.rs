//! Spelling tables: each closed set of policy values is declared once, as a list of
//! `spelling = Variant` pairs. The enum, its `SPELLINGS` table, its `NAMES` (the accepted
//! spellings for usage errors), `name` and `parse` all come from that one list.

/// Declares a closed set of spellings: the enum, `SPELLINGS`, `NAMES`, `name` and `parse`.
macro_rules! spelled_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $text:literal
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
        }

        impl $name {
            /// Every spelling with its value, in documentation order.
            pub const SPELLINGS: &'static [(&'static str, Self)] = &[
                $( ($text, Self::$variant), )+
            ];

            /// The accepted spellings, in documentation order, for usage errors.
            pub const NAMES: &'static [&'static str] = &[
                $( $text, )+
            ];

            /// The spelling of this value.
            #[must_use]
            pub fn name(self) -> &'static str {
                Self::SPELLINGS
                    .iter()
                    .find(|entry| entry.1 == self)
                    .map_or("", |entry| entry.0)
            }

            /// Parses a spelling. Any other text is `None`.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                Self::SPELLINGS
                    .iter()
                    .find(|entry| entry.0 == text)
                    .map(|entry| entry.1)
            }
        }
    };
}

/// A spelling table for a type this crate does not define (such as the IR's colour spaces): the
/// table and its accepted names, from one list.
macro_rules! spelling_table {
    ($table:ident, $names:ident : $ty:ty = [ $( $text:literal => $value:expr ),+ $(,)? ]) => {
        pub(crate) const $table: &[(&str, $ty)] = &[ $( ($text, $value) ),+ ];
        pub(crate) const $names: &[&str] = &[ $( $text ),+ ];
    };
}
