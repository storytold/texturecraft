//! A shelf tile's name and how many lines it may take under the thumbnail

/// A tile's visible name and the most lines it wraps onto in a grid (a list row keeps one)
#[derive(Clone, Copy)]
pub(crate) struct TileLabel<'a> {
    pub(crate) text: &'a str,
    pub(crate) lines: usize,
}

impl<'a> TileLabel<'a> {
    /// A name on one line, cut with "…" when it is too long
    pub(crate) fn one_line(text: &'a str) -> Self {
        TileLabel { text, lines: 1 }
    }

    /// A name that may wrap onto a second line, for assets whose names differ only at the end
    pub(crate) fn two_lines(text: &'a str) -> Self {
        TileLabel { text, lines: 2 }
    }
}
