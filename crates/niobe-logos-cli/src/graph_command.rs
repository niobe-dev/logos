// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos graph [<part>] [--json]`: one level of the graph — the parts
//! directly under a part and the links between them — drawn in box
//! characters, a part above the parts it uses wherever the links allow,
//! with every link listed under the picture; or, where the level cannot be
//! drawn so that no line runs along another or through a box, its uses as
//! a matrix. `--json` gives the graph answer an agent is given with the
//! drawing beside it: each box's place and size in cells and each line's
//! route, or the matrix.

use std::ffi::OsStr;
use std::fmt::Write as _;

use niobe_logos_proto::answer::{Boxes, Drawing, DrawnGraph, GraphRead, Matrix};
use niobe_logos_proto::ask;
use niobe_logos_proto::budget::{Json, MOST};

use crate::attention_command::grouped;
use crate::drawing::{self, Drawn};
use crate::node_command::{left_out, link_line, part_shown, shown, tier_lines};
use crate::{Failure, answering, failed};

/// The level under `asked`, the root's where none is named, drawn, as JSON
/// where `json` says, else as text.
pub(crate) fn run_graph(asked: Option<&OsStr>, json: bool) -> Result<String, Failure> {
    let at = asked
        .map(|written| {
            written
                .to_str()
                .map(str::to_owned)
                .ok_or_else(|| failed("a part is named in UTF-8"))
        })
        .transpose()?;
    let asked = ask::Graph {
        at,
        budget: Some(MOST),
    };
    if json {
        let mut text =
            serde_json::to_string_pretty(&drawn(&mut answering::Serving::default(), &asked)?)
                .map_err(failed)?;
        text.push('\n');
        return Ok(text);
    }
    let graph = answering::graph::<Json>(&mut answering::Serving::default(), &asked)?;
    Ok(written(&graph, &drawing::drawn(&graph)))
}

/// The level `asked` names, read and drawn: the answer `logos serve` gives
/// a program that paints the level itself.
pub(crate) fn drawn(
    serving: &mut answering::Serving,
    asked: &ask::Graph,
) -> Result<DrawnGraph, Failure> {
    let graph = answering::graph::<Json>(serving, asked)?;
    let drawing = drawing::drawn(&graph).drawing;
    Ok(DrawnGraph { graph, drawing })
}

fn written(graph: &GraphRead, drawn: &Drawn) -> String {
    let mut out = String::new();
    let parts = graph.parts.len() + graph.left_out.parts;
    let links = graph.links.len() + graph.left_out.links;
    let _ = writeln!(
        out,
        "{}: {parts} part{} under it{}, {links} link{} between them{}",
        part_shown(&graph.at),
        if parts == 1 { "" } else { "s" },
        left_out(graph.left_out.parts),
        if links == 1 { "" } else { "s" },
        left_out(graph.left_out.links),
    );
    match &drawn.drawing {
        Drawing::Boxes(boxes) => {
            out.push('\n');
            for row in &drawn.picture {
                let _ = writeln!(out, "{row}");
            }
            out.push('\n');
            listed(&mut out, graph, Some(boxes));
        }
        Drawing::Matrix(matrix) => {
            matrix_written(&mut out, matrix);
            listed(&mut out, graph, None);
        }
    }
    out
}

/// Every link, the most used first, then those drawn rising and those the
/// drawing leaves out, and what the uses were read from.
fn listed(out: &mut String, graph: &GraphRead, boxes: Option<&Boxes>) {
    if !graph.links.is_empty() {
        let _ = writeln!(out, "links, the most used first:");
    }
    for link in &graph.links {
        let _ = writeln!(out, "  {}", link_line(link));
    }
    if let Some(boxes) = boxes {
        let rising: Vec<String> = boxes
            .lines
            .iter()
            .filter(|line| line.rises)
            .map(|line| format!("{} uses {}", shown(&line.from), shown(&line.to)))
            .collect();
        if !rising.is_empty() {
            let _ = writeln!(
                out,
                "drawn rising, a part using one drawn above it: {}",
                rising.join("; ")
            );
        }
        let implied: Vec<String> = boxes
            .implied
            .iter()
            .map(|ends| format!("{} uses {}", shown(&ends.from), shown(&ends.to)))
            .collect();
        if !implied.is_empty() {
            let _ = writeln!(
                out,
                "not drawn, since lines through other parts already join them: {}",
                implied.join("; ")
            );
        }
    }
    tier_lines(out, &graph.tier);
}

/// The matrix as a table: a row for each part using, a column for each
/// part used, numbered in the order a drawing would keep, `·` where it uses
/// none.
pub(crate) fn matrix_written(out: &mut String, matrix: &Matrix) {
    let _ = writeln!(
        out,
        "not drawn, since {}; its uses instead, each row's of each column's:",
        matrix.why
    );
    let figures: Vec<Vec<String>> = matrix
        .uses
        .iter()
        .map(|row| {
            row.iter()
                .map(|&uses| match uses {
                    0 => "·".to_owned(),
                    uses => grouped(uses),
                })
                .collect()
        })
        .collect();
    let numbers = matrix.parts.len().to_string().len();
    let wide = figures
        .iter()
        .flatten()
        .map(|figure| figure.chars().count())
        .max()
        .unwrap_or(1)
        .max(numbers);
    let _ = write!(out, "  {:>numbers$}", "");
    for column in 1..=matrix.parts.len() {
        let _ = write!(out, " {column:>wide$}");
    }
    out.push('\n');
    for (row, (part, figures)) in matrix.parts.iter().zip(&figures).enumerate() {
        let _ = write!(out, "  {:>numbers$}", row + 1);
        for figure in figures {
            let _ = write!(out, " {figure:>wide$}");
        }
        let _ = writeln!(out, "  {}", shown(part));
    }
}
