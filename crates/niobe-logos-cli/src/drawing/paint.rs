// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A drawing painted in box characters, one character to a cell, so it
//! reads in any terminal and in a file alike. Each cell a line passes
//! through remembers which ways the lines leave it, so where two cross the
//! cell shows both; a line's head is drawn over that, and the boxes over
//! everything, a line leaving or reaching a box marked on its frame.

/// A cell, as its column and its row from the top left.
type Cell = (i32, i32);

const RIGHT: u8 = 1;
const LEFT: u8 = 2;
const DOWN: u8 = 4;
const UP: u8 = 8;

/// A frame to paint: its top left cell, its size, and the rows of text
/// inside it, already one cell to a character.
pub(crate) struct Frame<'a> {
    pub(crate) column: i32,
    pub(crate) row: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) label: &'a [String],
}

/// A line to paint: the cells it starts at, turns at and ends at, its head
/// at the last.
pub(crate) struct Stroke<'a> {
    pub(crate) route: &'a [Cell],
    pub(crate) rises: bool,
}

/// The drawing as rows of text, `columns` wide at most, each without the
/// spaces it would end in.
pub(crate) fn painted(
    columns: i32,
    rows: i32,
    frames: &[Frame<'_>],
    strokes: &[Stroke<'_>],
) -> Vec<String> {
    let mut canvas = Canvas::new(columns, rows);
    let mut ways = vec![0u8; canvas.cells.len()];
    for stroke in strokes {
        for pair in stroke.route.windows(2) {
            canvas.trace(&mut ways, pair[0], pair[1]);
        }
    }
    for (at, &way) in ways.iter().enumerate() {
        if way != 0 {
            canvas.cells[at] = glyph(way);
        }
    }
    for stroke in strokes {
        if let Some(&head) = stroke.route.last() {
            canvas.put(head, if stroke.rises { '▲' } else { '▼' });
        }
    }
    for frame in frames {
        canvas.frame(frame);
    }
    for stroke in strokes {
        if let Some(&(column, row)) = stroke.route.first() {
            let leaves_below = canvas.get((column, row - 1)) == Some('─');
            let leaves_above = canvas.get((column, row + 1)) == Some('─');
            if stroke.rises && leaves_above {
                canvas.put((column, row + 1), '┴');
            } else if !stroke.rises && leaves_below {
                canvas.put((column, row - 1), '┬');
            }
        }
    }
    canvas.rows()
}

/// The character for a cell lines leave in the ways `way` holds.
fn glyph(way: u8) -> char {
    match way {
        RIGHT | LEFT | 3 => '─',
        DOWN | UP | 12 => '│',
        5 => '╭',
        6 => '╮',
        9 => '╰',
        10 => '╯',
        7 => '┬',
        11 => '┴',
        13 => '├',
        14 => '┤',
        _ => '┼',
    }
}

struct Canvas {
    columns: i32,
    rows: i32,
    cells: Vec<char>,
}

impl Canvas {
    fn new(columns: i32, rows: i32) -> Self {
        let size = usize::try_from(columns.max(0))
            .unwrap_or(0)
            .saturating_mul(usize::try_from(rows.max(0)).unwrap_or(0));
        Self {
            columns: columns.max(0),
            rows: rows.max(0),
            cells: vec![' '; size],
        }
    }

    fn index(&self, (column, row): Cell) -> Option<usize> {
        if column < 0 || row < 0 || column >= self.columns || row >= self.rows {
            return None;
        }
        usize::try_from(row * self.columns + column).ok()
    }

    fn get(&self, cell: Cell) -> Option<char> {
        self.index(cell).and_then(|at| self.cells.get(at).copied())
    }

    fn put(&mut self, cell: Cell, glyph: char) {
        if let Some(at) = self.index(cell)
            && let Some(slot) = self.cells.get_mut(at)
        {
            *slot = glyph;
        }
    }

    /// Marks each cell from `start` to `end`, a straight run, with the way
    /// the line leaves it and the way it came in.
    fn trace(&self, ways: &mut [u8], start: Cell, end: Cell) {
        let step = ((end.0 - start.0).signum(), (end.1 - start.1).signum());
        let (out, into) = match step {
            (1, _) => (RIGHT, LEFT),
            (-1, _) => (LEFT, RIGHT),
            (_, 1) => (DOWN, UP),
            (_, -1) => (UP, DOWN),
            _ => return,
        };
        let mut at = start;
        while at != end {
            if let Some(index) = self.index(at) {
                ways[index] |= out;
            }
            at = (at.0 + step.0, at.1 + step.1);
            if let Some(index) = self.index(at) {
                ways[index] |= into;
            }
        }
    }

    /// A frame drawn over whatever is under it, its label from its
    /// second row down.
    fn frame(&mut self, frame: &Frame<'_>) {
        let (left, top) = (frame.column, frame.row);
        let (right, bottom) = (left + frame.width - 1, top + frame.height - 1);
        for column in left..=right {
            for row in top..=bottom {
                let glyph = match (column, row) {
                    (c, r) if c == left && r == top => '╭',
                    (c, r) if c == right && r == top => '╮',
                    (c, r) if c == left && r == bottom => '╰',
                    (c, r) if c == right && r == bottom => '╯',
                    (_, r) if r == top || r == bottom => '─',
                    (c, _) if c == left || c == right => '│',
                    _ => ' ',
                };
                self.put((column, row), glyph);
            }
        }
        for (row, text) in (top + 1..bottom).zip(frame.label) {
            for (offset, glyph) in (2..).zip(text.chars()) {
                if left + offset < right {
                    self.put((left + offset, row), glyph);
                }
            }
        }
    }

    fn rows(&self) -> Vec<String> {
        let width = usize::try_from(self.columns).unwrap_or(0).max(1);
        self.cells
            .chunks(width)
            .map(|row| row.iter().collect::<String>().trim_end().to_owned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_boxes_and_the_line_between_paint_as_box_characters() {
        let frames = [
            Frame {
                column: 0,
                row: 0,
                width: 7,
                height: 3,
                label: &["app".to_owned()],
            },
            Frame {
                column: 0,
                row: 5,
                width: 7,
                height: 3,
                label: &["lib".to_owned()],
            },
        ];
        let route = [(3, 3), (3, 4)];
        let strokes = [Stroke {
            route: &route,
            rises: false,
        }];
        assert_eq!(
            painted(7, 8, &frames, &strokes),
            [
                "╭─────╮",
                "│ app │",
                "╰──┬──╯",
                "   │",
                "   ▼",
                "╭─────╮",
                "│ lib │",
                "╰─────╯",
            ]
        );
    }

    #[test]
    fn two_lines_crossing_show_both() {
        let across = [(0, 1), (4, 1)];
        let down = [(2, 0), (2, 3)];
        let strokes = [
            Stroke {
                route: &across,
                rises: false,
            },
            Stroke {
                route: &down,
                rises: false,
            },
        ];
        assert_eq!(painted(5, 4, &[], &strokes), ["  │", "──┼─▼", "  │", "  ▼"]);
    }
}
