// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Boxes and the links between them laid out top to bottom in whole
//! character cells. graphlay decides each box's layer, the order within a
//! layer, the columns and the way each link goes; it works in pixels, so
//! [`flow`] then puts its answer on cells: each column rounded to a cell,
//! each sideways run of a link given a row under the layer it leaves, runs
//! that would touch on rows of their own, and an upright that rounding put
//! on another line or a box's edge moved aside. It knows nothing of
//! terminals or of what the boxes are.

use std::collections::{BTreeSet, HashMap};

use graphlay::{
    Effort, GraphBuilder, Layout, LayoutOptions, MergeEdges, Node, PortCentring, PortSides, Size,
    Spacing,
};

/// Pixels to a cell: graphlay is tuned for boxes some hundred pixels wide.
const CELL: f64 = 12.0;

/// A cell, as its column and its row from the top left.
pub(crate) type Cell = (i32, i32);

/// A box: its top left cell and how many cells wide and tall it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) column: i32,
    pub(crate) row: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

impl Placed {
    fn holds_column(&self, column: i32) -> bool {
        column >= self.column && column < self.column + self.width
    }
}

/// Every box, every link as the cells it starts at, turns at and ends at,
/// and how many columns and rows the whole takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Laid {
    pub(crate) boxes: Vec<Placed>,
    pub(crate) lines: Vec<Vec<Cell>>,
    pub(crate) size: Cell,
}

/// Times the whole is laid out again, a column wider apart each time,
/// before a level is given up as too tangled to draw.
const WIDER: i32 = 4;

/// Above this many lines left touching, a drawing is laid out again with
/// more room rather than searched for uprights to move.
const SEARCHED: usize = 12;

/// Rounds of moving one upright, the move that helps most first.
const MOVES: usize = 8;

/// The boxes of `sizes` and the `links` between them, by their places in
/// `sizes`, laid out with `apart` free columns between boxes side by side.
/// Every link goes down — a link that would go up is the caller's to turn
/// round — and no box is left without a link, since graphlay stands such a
/// box in no layer. `None` where lines still run along one another or
/// through a box after laying it out [`WIDER`] times: such a tangle says
/// nothing as a picture.
pub(crate) fn flow(sizes: &[Cell], links: &[(usize, usize)], apart: i32) -> Option<Laid> {
    let sizes: Vec<Cell> = sizes
        .iter()
        .enumerate()
        .map(|(index, &(width, height))| (width.max(2 * ends(links, index) + 3), height))
        .collect();
    (0..WIDER).find_map(|more| {
        lay(&sizes, links, apart + more, 2 + more)
            .filter(|laid| trouble(&laid.boxes, &laid.lines).0 == 0)
    })
}

/// The most links on one side of a box, which it must be wide enough to
/// take each a column apart.
fn ends(links: &[(usize, usize)], index: usize) -> i32 {
    let out = links.iter().filter(|link| link.0 == index).count();
    let into = links.iter().filter(|link| link.1 == index).count();
    i32::try_from(out.max(into)).unwrap_or(i32::MAX / 4)
}

fn lay(sizes: &[Cell], links: &[(usize, usize)], apart: i32, clear: i32) -> Option<Laid> {
    let mut builder = GraphBuilder::new();
    let ids: Vec<_> = sizes
        .iter()
        .map(|&(width, height)| {
            builder.add_node(Node {
                size: Size::new(f64::from(width) * CELL, f64::from(height) * CELL),
                ..Node::default()
            })
        })
        .collect();
    for &(from, to) in links {
        builder.connect(*ids.get(from)?, *ids.get(to)?);
    }
    let layout = graphlay::layout(&builder.build(), &options(apart, clear)).ok()?;
    fitted(&layout, sizes, links)
}

fn options(apart: i32, clear: i32) -> LayoutOptions {
    let mut options = LayoutOptions::process_map();
    let gap = 2.0 * CELL;
    options.spacing = Spacing {
        layer_gap: gap,
        narrow_layer_gap: gap,
        node_gap: f64::from(apart) * CELL,
        dummy_gap: f64::from(clear) * CELL,
        port_gap: 2.0 * gap,
        port_stroke_clear: 0.0,
        stub: CELL / 2.0,
        bundle_lane_gap: gap,
        ..Spacing::layered()
    };
    options.routing.lane_gap = CELL;
    options.routing.merge_edges = MergeEdges::None;
    options.routing.port_sides = PortSides::FacingOnly;
    options.routing.centre_ports = PortCentring::All;
    options.effort = Effort::Balanced;
    options
}

/// A link as the columns it goes down and the turns between them: under
/// which layer, and how far down among the turns there graphlay put it.
#[derive(Debug, Clone)]
struct Way {
    columns: Vec<i32>,
    turns: Vec<(usize, f64)>,
}

/// What stays put while the lines are put right: each box's layer and
/// column.
struct Board<'a> {
    sizes: &'a [Cell],
    links: &'a [(usize, usize)],
    layer: Vec<usize>,
    columns: Vec<i32>,
    layers: usize,
}

fn fitted(layout: &Layout, sizes: &[Cell], links: &[(usize, usize)]) -> Option<Laid> {
    let left = layout.bounds.min.x;
    let column = |x: f64| -> i32 { round_to_cell((x - left) / CELL) };
    let mut ranks: Vec<i32> = layout.nodes.iter().filter_map(|node| node.rank).collect();
    ranks.sort_unstable();
    ranks.dedup();
    let layer: Vec<usize> = layout
        .nodes
        .iter()
        .map(|node| {
            node.rank
                .and_then(|rank| ranks.binary_search(&rank).ok())
                .unwrap_or(0)
        })
        .collect();
    let middles: Vec<f64> = (0..ranks.len())
        .map(|wanted| {
            layout
                .nodes
                .iter()
                .zip(&layer)
                .find(|(_, at)| **at == wanted)
                .map_or(0.0, |(node, _)| node.center.y)
        })
        .collect();
    let columns: Vec<i32> = layout
        .nodes
        .iter()
        .map(|node| column(node.center.x - node.size.width / 2.0))
        .collect();
    let mut ways = Vec::with_capacity(links.len());
    for (edge, &(from, to)) in layout.edges.iter().zip(links) {
        let first = edge.points.first()?;
        let mut way = Way {
            columns: vec![column(first.x)],
            turns: Vec::new(),
        };
        for pair in edge.points.windows(2) {
            if column(pair[0].x) == column(pair[1].x) {
                continue;
            }
            let y = (pair[0].y + pair[1].y) / 2.0;
            let above = middles.iter().filter(|middle| **middle < y).count();
            way.columns.push(column(pair[1].x));
            way.turns.push((above.max(1) - 1, y));
        }
        let within = |x: i32, index: usize| -> i32 {
            let low = columns[index] + 1;
            x.clamp(low, (columns[index] + sizes[index].0 - 2).max(low))
        };
        let last = way.columns.len() - 1;
        if last == 0 {
            let (start, end) = (within(way.columns[0], from), within(way.columns[0], to));
            if start == end {
                way.columns[0] = start;
            } else {
                way.columns = vec![start, end];
                way.turns = vec![(layer[from], f64::MAX)];
            }
        } else {
            way.columns[0] = within(way.columns[0], from);
            way.columns[last] = within(way.columns[last], to);
        }
        ways.push(way);
    }
    if ways.len() != links.len() {
        return None;
    }
    let board = Board {
        sizes,
        links,
        layer,
        columns,
        layers: ranks.len(),
    };
    Some(settled(&board, &mut ways))
}

/// A pixel position in cells, rounded to the nearest: a layout's size is
/// held to what fits an `i32` long before a drawing is wanted.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a column is a few hundred cells; `as` saturates at the ends"
)]
fn round_to_cell(cells: f64) -> i32 {
    cells.round() as i32
}

/// Columns a fraction of a cell apart round to one. Where that puts a line
/// on another or on a box, an upright is moved aside, by the fewest cells
/// that help most, until nothing is left to put right or nothing helps.
fn settled(board: &Board, ways: &mut [Way]) -> Laid {
    let mut laid = board.rows(ways);
    let (mut bad, mut whose) = trouble(&laid.boxes, &laid.lines);
    let rounds = if bad > SEARCHED { 0 } else { MOVES };
    for _ in 0..rounds {
        if bad == 0 {
            break;
        }
        let Some((left, link, upright, to)) =
            best_move(board, ways, &whose).filter(|best| best.0 < bad)
        else {
            break;
        };
        ways[link].columns[upright] = to;
        laid = board.rows(ways);
        bad = left;
        whose = trouble(&laid.boxes, &laid.lines).1;
    }
    laid
}

/// The move of one upright of one of `whose` links, by one to four
/// columns, that leaves the fewest cells in trouble: how many, the link,
/// the upright and the column it goes to.
fn best_move(
    board: &Board,
    ways: &mut [Way],
    whose: &BTreeSet<usize>,
) -> Option<(usize, usize, usize, i32)> {
    let mut best: Option<(usize, usize, usize, i32)> = None;
    for &link in whose {
        let (from, to) = board.links[link];
        for upright in 0..ways[link].columns.len() {
            let was = ways[link].columns[upright];
            for by in (1..=4).flat_map(|step| [-step, step]) {
                let column = was + by;
                let inside = |index: usize| {
                    column > board.columns[index]
                        && column < board.columns[index] + board.sizes[index].0 - 1
                };
                let first = upright == 0;
                let last = upright == ways[link].turns.len();
                if column < 0 || first && !inside(from) || last && !inside(to) {
                    continue;
                }
                ways[link].columns[upright] = column;
                let tried = board.rows(ways);
                let left = trouble(&tried.boxes, &tried.lines).0;
                if best.is_none_or(|(least, ..)| left < least) {
                    best = Some((left, link, upright, column));
                }
                ways[link].columns[upright] = was;
            }
        }
    }
    best
}

/// How many cells hold two lines going the same way, or a line and the
/// inside of a box, and the links those lines are. A box's top row is kept
/// for the heads of the lines that end at it, so a line may end there.
pub(crate) fn trouble(boxes: &[Placed], lines: &[Vec<Cell>]) -> (usize, BTreeSet<usize>) {
    let mut seen: HashMap<(Cell, bool), usize> = HashMap::new();
    let mut bad = 0;
    let mut whose = BTreeSet::new();
    for (link, line) in lines.iter().enumerate() {
        for pair in line.windows(2) {
            let flat = pair[0].1 == pair[1].1;
            let (high, low) = (pair[0].1.min(pair[1].1), pair[0].1.max(pair[1].1));
            let (left, right) = (pair[0].0.min(pair[1].0), pair[0].0.max(pair[1].0));
            for column in left..=right {
                for row in high..=low - i32::from(!flat) {
                    if boxes.iter().any(|placed| {
                        placed.holds_column(column)
                            && row > placed.row
                            && row < placed.row + placed.height
                    }) {
                        bad += 1;
                        whose.insert(link);
                    }
                    if let Some(other) = seen
                        .insert(((column, row), flat), link)
                        .filter(|&other| other != link)
                    {
                        bad += 1;
                        whose.extend([link, other]);
                    }
                }
            }
        }
    }
    (bad, whose)
}

/// A stretch of a link that runs sideways under a layer, and the row among
/// the turns there it is given.
struct Run {
    under: usize,
    height: f64,
    left: i32,
    right: i32,
    link: usize,
    turn: usize,
    row: i32,
}

impl Board<'_> {
    /// Gives every sideways run a row and lays the boxes and lines out on
    /// them. Taken in the order graphlay put them, a run goes one row below
    /// the lowest run under the same layer it would touch, so none change
    /// places.
    fn rows(&self, ways: &[Way]) -> Laid {
        let mut runs = self.runs(ways);
        let mut rows = vec![0; self.layers];
        for at in 0..runs.len() {
            let (done, rest) = runs.split_at_mut(at);
            let run = &mut rest[0];
            run.row = done
                .iter()
                .filter(|other| {
                    other.under == run.under && other.left <= run.right && run.left <= other.right
                })
                .map(|other| other.row + 1)
                .max()
                .unwrap_or(0);
            if let Some(count) = rows.get_mut(run.under) {
                *count = (*count).max(run.row + 1);
            }
        }
        let tallest = |layer: usize| {
            self.sizes
                .iter()
                .zip(&self.layer)
                .filter(|(_, at)| **at == layer)
                .map(|(size, _)| size.1)
                .max()
                .unwrap_or(0)
        };
        let (mut top, mut foot) = (vec![0; self.layers], vec![0; self.layers]);
        for layer in 0..self.layers {
            if layer > 0 {
                top[layer] = foot[layer - 1] + 1 + rows[layer - 1];
            }
            foot[layer] = top[layer] + tallest(layer);
        }
        let boxes: Vec<Placed> = self
            .sizes
            .iter()
            .enumerate()
            .map(|(index, &(width, height))| Placed {
                column: self.columns[index],
                row: top.get(self.layer[index]).copied().unwrap_or(0),
                width,
                height,
            })
            .collect();
        let mut lines: Vec<Vec<Cell>> = ways
            .iter()
            .zip(self.links)
            .map(|(way, &(from, _))| {
                let start = way.columns.first().copied().unwrap_or(0);
                vec![(start, boxes[from].row + boxes[from].height)]
            })
            .collect();
        runs.sort_by_key(|run| (run.link, run.turn));
        for run in runs {
            let row = foot.get(run.under).copied().unwrap_or(0) + 1 + run.row;
            let way = &ways[run.link];
            lines[run.link].extend([
                (way.columns[run.turn], row),
                (way.columns[run.turn + 1], row),
            ]);
        }
        for (line, &(_, to)) in lines.iter_mut().zip(self.links) {
            let column = line.last().map_or(0, |cell| cell.0);
            line.push((column, boxes[to].row));
        }
        let wide = boxes
            .iter()
            .map(|placed| placed.column + placed.width)
            .chain(lines.iter().flatten().map(|cell| cell.0 + 1))
            .max()
            .unwrap_or(0);
        Laid {
            boxes,
            lines,
            size: (wide, foot.last().copied().unwrap_or(0)),
        }
    }

    fn runs(&self, ways: &[Way]) -> Vec<Run> {
        let mut runs: Vec<Run> = ways
            .iter()
            .enumerate()
            .flat_map(|(link, way)| {
                way.turns
                    .iter()
                    .enumerate()
                    .map(move |(turn, &(under, height))| {
                        let (a, b) = (way.columns[turn], way.columns[turn + 1]);
                        Run {
                            under,
                            height,
                            left: a.min(b),
                            right: a.max(b),
                            link,
                            turn,
                            row: 0,
                        }
                    })
            })
            .filter(|run| run.left != run.right)
            .collect();
        runs.sort_by(|a, b| {
            a.under
                .cmp(&b.under)
                .then(a.height.total_cmp(&b.height))
                .then((a.link, a.turn).cmp(&(b.link, b.turn)))
        });
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seeded xorshift, so every run lays out the same graphs.
    struct Seeded(u64);

    impl Seeded {
        fn below(&mut self, bound: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(bound).expect("small")).expect("small")
        }
    }

    /// Graphs shaped as a level of code is: 2 to 21 boxes of a name's
    /// width, a chain of links each to one of the few boxes before, links
    /// further down beside them, and here and there a pair linked twice, as
    /// two parts that use each other are once one link is turned round.
    /// A level to lay out: each box's size and the links between them.
    type Level = (Vec<Cell>, Vec<(usize, usize)>);

    fn graphs(count: usize) -> Vec<Level> {
        let mut seeded = Seeded(88_172_645_463_325_252);
        (0..count)
            .map(|_| {
                let boxes = 2 + seeded.below(20);
                let mut links: Vec<(usize, usize)> = (1..boxes)
                    .map(|to| (to - 1 - seeded.below(to.min(4)), to))
                    .collect();
                for _ in 0..seeded.below(boxes) {
                    let from = seeded.below(boxes - 1);
                    links.push((from, from + 1 + seeded.below(boxes - from - 1)));
                }
                links.sort_unstable();
                links.dedup();
                for at in 0..links.len() {
                    if seeded.below(8) == 0 {
                        links.push(links[at]);
                    }
                }
                let sizes = (0..boxes)
                    .map(|_| {
                        let width = 9 + i32::try_from(seeded.below(16)).expect("small");
                        (width, 4)
                    })
                    .collect();
                (sizes, links)
            })
            .collect()
    }

    fn overlap(a: &Placed, b: &Placed) -> bool {
        a.column < b.column + b.width
            && b.column < a.column + a.width
            && a.row < b.row + b.height
            && b.row < a.row + a.height
    }

    #[test]
    fn trouble_counts_a_line_through_a_box_and_two_along_each_other_but_not_a_crossing() {
        let boxed = [Placed {
            column: 0,
            row: 0,
            width: 5,
            height: 4,
        }];
        let to_the_head = vec![(2, -3), (2, 0)];
        assert_eq!(
            trouble(&boxed, &[to_the_head]).0,
            0,
            "a head sits over the frame"
        );
        let through = vec![(2, -3), (2, 6)];
        assert_eq!(
            trouble(&boxed, &[through]),
            (3, BTreeSet::from([0])),
            "the frame's three rows"
        );
        let along = [vec![(10, 0), (10, 3)], vec![(10, 1), (10, 5)]];
        assert_eq!(trouble(&[], &along), (2, BTreeSet::from([0, 1])));
        let crossing = [vec![(10, 0), (10, 4)], vec![(8, 2), (12, 2)]];
        assert_eq!(trouble(&[], &crossing).0, 0);
    }

    #[test]
    fn what_is_drawn_keeps_every_line_clear_and_hardly_a_level_is_refused() {
        let all = graphs(1000);
        let mut refused = 0;
        for (sizes, links) in &all {
            let Some(laid) = flow(sizes, links, 3) else {
                refused += 1;
                continue;
            };
            for (at, a) in laid.boxes.iter().enumerate() {
                for b in &laid.boxes[..at] {
                    assert!(!overlap(a, b), "{a:?} and {b:?} overlap");
                }
            }
            for (line, &(from, to)) in laid.lines.iter().zip(links) {
                for pair in line.windows(2) {
                    let straight = pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1;
                    assert!(straight && pair[0].1 <= pair[1].1, "{line:?}");
                }
                let (start, end) = (line[0], line[line.len() - 1]);
                let (source, target) = (&laid.boxes[from], &laid.boxes[to]);
                assert!(
                    source.holds_column(start.0) && start.1 == source.row + source.height,
                    "{line:?} does not leave the foot of {source:?}"
                );
                assert!(
                    target.holds_column(end.0) && end.1 == target.row,
                    "{line:?} does not reach the head of {target:?}"
                );
            }
            assert_eq!(trouble(&laid.boxes, &laid.lines).0, 0);
        }
        assert!(
            refused * 200 <= all.len(),
            "refused {refused} of {}",
            all.len()
        );
    }
}
