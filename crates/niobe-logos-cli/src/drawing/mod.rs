// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A level of the graph drawn: each part a box, each link a line from the
//! part using to the part used, a part above the parts it uses wherever
//! the links allow. graphlay lays the boxes and lines out ([`flow`]); the
//! order the links go in ([`order`]), the fitting to character cells and
//! the painting ([`paint`]) are Logos' own. A level that cannot be drawn
//! so that no line runs along another or through a box, or that holds
//! more parts than a picture of it says anything with, is given as the
//! matrix of its uses instead.

pub(crate) mod flow;
pub(crate) mod order;
pub(crate) mod paint;

use std::collections::HashMap;

use niobe_logos_proto::answer::{Boxes, Drawing, DrawnBox, DrawnLine, GraphRead, LinkEnds, Matrix};

use flow::{Cell, Placed};
use order::{Ordered, Weighed};

/// Above this many parts a level is given as its matrix: a picture of more
/// says less than the table.
pub(crate) const MOST_DRAWN: usize = 40;

/// Free columns between two boxes side by side.
const APART: i32 = 3;

/// Rows a box takes in the layout beside its label's: one kept above its
/// frame for the heads of the lines that end at it, then the frame's two.
const BOX_ROWS: i32 = 3;

/// Free columns around a label inside its frame: the frame's own and a
/// space on each side.
const FRAMED: i32 = 4;

/// The widest a label is drawn, in characters, before it is cut.
const LABEL_MOST: usize = 40;

/// Parts no drawn line joins stand in rows under the drawing, wrapped at
/// the drawing's width or at this many columns, whichever is wider.
const ROW_MOST: i32 = 100;

/// A drawing worked out: the answer's shape, and the rows of text it
/// paints as, none for a matrix.
pub(crate) struct Drawn {
    pub(crate) drawing: Drawing,
    pub(crate) picture: Vec<String>,
}

/// The level `graph` holds, drawn.
pub(crate) fn drawn(graph: &GraphRead) -> Drawn {
    let names: Vec<&str> = graph.parts.iter().map(|part| part.part.as_str()).collect();
    let place: HashMap<&str, usize> = names
        .iter()
        .enumerate()
        .map(|(index, name)| (*name, index))
        .collect();
    let links: Vec<Weighed> = graph
        .links
        .iter()
        .filter_map(|link| {
            Some(Weighed {
                from: *place.get(link.from.as_str())?,
                to: *place.get(link.to.as_str())?,
                uses: link.uses,
            })
        })
        .filter(|link| link.from != link.to)
        .collect();
    let labels: Vec<Vec<String>> = graph
        .parts
        .iter()
        .map(|part| vec![label(&part.name)])
        .collect();
    laid_out(&names, &labels, &links)
}

/// The parts `names` names drawn with `links` between them, each box
/// holding its rows of `labels`.
pub(crate) fn laid_out(names: &[&str], labels: &[Vec<String>], links: &[Weighed]) -> Drawn {
    let ordered = order::ordered(names.len(), links);
    if names.len() > MOST_DRAWN {
        return matrix(
            names,
            links,
            &ordered,
            format!("it holds more than {MOST_DRAWN} parts"),
        );
    }
    match boxes(names, labels, links, &ordered) {
        Some(drawn) => drawn,
        None => matrix(
            names,
            links,
            &ordered,
            "its links cannot be drawn with no line along another or through a box".to_owned(),
        ),
    }
}

/// A part's name as a box shows it: every character one cell, so anything
/// but printable ASCII is written as its escape, and cut to
/// [`LABEL_MOST`] characters.
pub(crate) fn label(name: &str) -> String {
    let written: String = name
        .chars()
        .flat_map(|character| {
            let plain = character.is_ascii_graphic() || character == ' ';
            let shown: Vec<char> = if plain {
                vec![character]
            } else {
                character.escape_unicode().collect()
            };
            shown
        })
        .collect();
    if written.chars().count() <= LABEL_MOST {
        return written;
    }
    let mut cut: String = written.chars().take(LABEL_MOST - 3).collect();
    cut.push_str("...");
    cut
}

fn boxes(
    names: &[&str],
    labels: &[Vec<String>],
    links: &[Weighed],
    ordered: &Ordered,
) -> Option<Drawn> {
    let drawn_links: Vec<usize> = (0..links.len())
        .filter(|index| !ordered.implied.contains(index))
        .collect();
    let mut tied: Vec<usize> = drawn_links
        .iter()
        .flat_map(|&index| [links[index].from, links[index].to])
        .collect();
    tied.sort_unstable();
    tied.dedup();
    let spot = |part: usize| tied.binary_search(&part).unwrap_or(0);
    let turned: Vec<(usize, usize)> = drawn_links
        .iter()
        .map(|&index| {
            let link = links[index];
            if ordered.rising.contains(&index) {
                (spot(link.to), spot(link.from))
            } else {
                (spot(link.from), spot(link.to))
            }
        })
        .collect();
    let size = |part: usize| {
        let rows = &labels[part];
        let wide = rows.iter().map(|row| width(row)).fold(0, i32::max);
        let tall = i32::try_from(rows.len()).unwrap_or(i32::MAX / 4);
        (wide + FRAMED, tall + BOX_ROWS)
    };
    let tied_sizes: Vec<Cell> = tied.iter().map(|&part| size(part)).collect();
    let laid = if tied.is_empty() {
        flow::Laid {
            boxes: Vec::new(),
            lines: Vec::new(),
            size: (0, 0),
        }
    } else {
        flow::flow(&tied_sizes, &turned, APART)?
    };
    let mut placed: Vec<Option<Placed>> = vec![None; names.len()];
    for (&part, laid_box) in tied.iter().zip(&laid.boxes) {
        placed[part] = Some(*laid_box);
    }
    let ((columns, rows), shift) = stand_apart(&mut placed, laid.size, size);
    // The row kept above the top layer for heads holds none, since no line
    // ends going down into the top layer: it is left off.
    for laid_box in placed.iter_mut().flatten() {
        laid_box.row -= 1;
    }
    let rows = (rows - 1).max(0);
    let lines: Vec<(usize, Vec<Cell>)> = drawn_links
        .iter()
        .zip(laid.lines)
        .map(|(&index, mut route)| {
            if ordered.rising.contains(&index) {
                route.reverse();
            }
            for cell in &mut route {
                cell.0 += shift;
                cell.1 -= 1;
            }
            (index, route)
        })
        .collect();
    let frames: Vec<paint::Frame<'_>> = placed
        .iter()
        .zip(labels)
        .filter_map(|(laid_box, label)| {
            let laid_box = (*laid_box)?;
            Some(paint::Frame {
                column: laid_box.column,
                row: laid_box.row + 1,
                width: laid_box.width,
                height: laid_box.height - 1,
                label,
            })
        })
        .collect();
    let strokes: Vec<paint::Stroke<'_>> = lines
        .iter()
        .map(|(index, route)| paint::Stroke {
            route,
            rises: ordered.rising.contains(index),
        })
        .collect();
    let picture = paint::painted(columns, rows, &frames, &strokes);
    let drawing = Drawing::Boxes(Boxes {
        columns: cells(columns),
        rows: cells(rows),
        boxes: names
            .iter()
            .zip(&placed)
            .filter_map(|(name, laid_box)| {
                let laid_box = (*laid_box)?;
                Some(DrawnBox {
                    part: (*name).to_owned(),
                    column: cells(laid_box.column),
                    row: cells(laid_box.row + 1),
                    width: cells(laid_box.width),
                    height: cells(laid_box.height - 1),
                })
            })
            .collect(),
        lines: lines
            .iter()
            .map(|(index, route)| DrawnLine {
                from: names[links[*index].from].to_owned(),
                to: names[links[*index].to].to_owned(),
                rises: ordered.rising.contains(index),
                route: route
                    .iter()
                    .map(|&(column, row)| [cells(column), cells(row)])
                    .collect(),
            })
            .collect(),
        implied: ordered
            .implied
            .iter()
            .map(|&index| LinkEnds {
                from: names[links[index].from].to_owned(),
                to: names[links[index].to].to_owned(),
            })
            .collect(),
    });
    Some(Drawn { drawing, picture })
}

/// Puts each part no drawn line joins in rows under the drawing, in the
/// level's order, the row each keeps for heads, which none ends in, left
/// blank between, and each row and the drawing in the middle of the widest
/// of them: the size of the whole, and how far right the drawing went.
fn stand_apart(
    placed: &mut [Option<Placed>],
    laid: Cell,
    size: impl Fn(usize) -> Cell,
) -> (Cell, i32) {
    let wrap = laid.0.max(ROW_MOST);
    let mut standing: Vec<(Vec<(usize, Placed)>, i32)> = Vec::new();
    let (mut column, mut row) = (0, laid.1);
    let mut rows = laid.1;
    for (part, _) in placed.iter().enumerate().filter(|(_, slot)| slot.is_none()) {
        let (width, height) = size(part);
        if column > 0 && column + width > wrap {
            column = 0;
            row += height;
        }
        if column == 0 {
            standing.push((Vec::new(), 0));
        }
        if let Some((boxes, end)) = standing.last_mut() {
            boxes.push((
                part,
                Placed {
                    column,
                    row,
                    width,
                    height,
                },
            ));
            *end = column + width;
        }
        rows = rows.max(row + height);
        column += width + APART;
    }
    let columns = standing.iter().map(|(_, end)| *end).fold(laid.0, i32::max);
    let shift = (columns - laid.0) / 2;
    for laid_box in placed.iter_mut().flatten() {
        laid_box.column += shift;
    }
    for (boxes, end) in standing {
        for (part, laid_box) in boxes {
            placed[part] = Some(Placed {
                column: laid_box.column + (columns - end) / 2,
                ..laid_box
            });
        }
    }
    ((columns, rows), shift)
}

/// A label's width in cells: one a character, since [`label`] keeps to
/// printable ASCII.
fn width(label: &str) -> i32 {
    i32::try_from(label.chars().count()).unwrap_or(i32::MAX / 4)
}

/// A cell's place as the answer gives it: never below the top left.
fn cells(at: i32) -> u32 {
    u32::try_from(at).unwrap_or(0)
}

fn matrix(names: &[&str], links: &[Weighed], ordered: &Ordered, why: String) -> Drawn {
    let mut at = vec![0; names.len()];
    for (place, &part) in ordered.order.iter().enumerate() {
        at[part] = place;
    }
    let mut uses = vec![vec![0u64; names.len()]; names.len()];
    for link in links {
        let cell = &mut uses[at[link.from]][at[link.to]];
        *cell = cell.saturating_add(link.uses);
    }
    Drawn {
        drawing: Drawing::Matrix(Matrix {
            why,
            parts: ordered
                .order
                .iter()
                .map(|&part| names[part].to_owned())
                .collect(),
            uses,
        }),
        picture: Vec::new(),
    }
}
