//! The output layer (design §1 to §6): every text the command prints is a `Doc` built by command logic, and one renderer
//! turns it into text for one stream's look. The sink is the only writer. Colour is decided per stream (`colour`), its
//! styles are the palette, and the layout belongs to textwrap, never to hand-aligned columns.

mod colour;
mod doc;
mod layout;
mod palette;
mod sink;

pub(crate) use colour::ColorChoice;
#[cfg(test)]
pub(crate) use colour::Mode;
pub(crate) use doc::{Block, Doc, Label, Level, Message, Role, Row, Text};
pub(crate) use palette::legend;
pub(crate) use sink::{Sink, Stream};
