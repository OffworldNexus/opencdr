//! The grid (design §5): a `Pairs` or a `Table` is laid out in aligned columns, `GAP` spaces after every column but the last.
//! Its cells are wrapped first, over their spans (`layout::wrapped`, ANSI-aware: it counts only the visible characters),
//! to the width their column is given. tabled then pads every line to its column and never wraps a cell itself: its own
//! wrap leaves the break space at the start of a continuation line whenever a line fills its column exactly.

use tabled::builder::Builder;
use tabled::settings::object::Columns;
use tabled::settings::{Modify, Padding, Style};
use textwrap::core::display_width;

use super::colour::Mode;
use super::doc::Text;
use super::layout::{GAP, wrapped};

/// The grid of `rows` in `mode`, its cells wrapped to `width` columns when the stream has a width. Each line carries its
/// padding; the caller trims the spaces that end it.
pub(super) fn grid(rows: &[Vec<Text>], mode: Mode, width: Option<usize>) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let natural = natural_widths(rows, columns);
    let widths = match width {
        Some(width) => fit(
            &natural,
            width.saturating_sub(GAP.saturating_mul(columns.saturating_sub(1))),
        ),
        None => natural,
    };
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            (0..columns)
                .map(|column| match (row.get(column), widths.get(column)) {
                    (Some(cell), Some(&width)) => wrapped(cell, width, "", "", mode).join("\n"),
                    _ => String::new(),
                })
                .collect()
        })
        .collect();
    let mut table = Builder::from(cells).build();
    table.with(Style::empty()).with(Padding::zero());
    for column in 0..columns.saturating_sub(1) {
        table.with(Modify::new(Columns::one(column)).with(Padding::new(0, GAP, 0, 0)));
    }
    table.to_string()
}

/// The width each column takes with no wrap: its widest cell.
fn natural_widths(rows: &[Vec<Text>], columns: usize) -> Vec<usize> {
    (0..columns)
        .map(|column| {
            rows.iter()
                .filter_map(|row| row.get(column))
                .map(|cell| display_width(&plain(cell)))
                .max()
                .unwrap_or(0)
        })
        .collect()
}

/// The widths the columns take within `budget` columns: the natural widths, with the widest column narrowed one column
/// at a time until they fit. A column never goes below one column.
fn fit(natural: &[usize], budget: usize) -> Vec<usize> {
    let mut widths = natural.to_vec();
    while widths.iter().sum::<usize>() > budget {
        let Some((index, widest)) = widths
            .iter()
            .copied()
            .enumerate()
            .max_by_key(|(_, width)| *width)
        else {
            break;
        };
        if widest <= 1 {
            break;
        }
        if let Some(width) = widths.get_mut(index) {
            *width = width.saturating_sub(1);
        }
    }
    widths
}

/// The plain text of a cell, with no styles.
fn plain(cell: &Text) -> String {
    cell.pieces().map(|(_, piece)| piece).collect()
}
