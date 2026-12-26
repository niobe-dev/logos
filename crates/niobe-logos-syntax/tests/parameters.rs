// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A function's parameters, the calls a file makes and the arguments they
//! bind, as the Rust reader reads them.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_syntax::{Argument, FileItems, Parameter, bound, read_rust};

const SOURCE: &str = "\
pub struct Shape;

impl Shape {
    pub fn scale(&self, by: f64, mut into: Vec<f64>) -> f64 {
        into.push(by);
        let by = by * 2.0;
        by
    }
}

pub fn area(shape: &Shape, (w, h): (f64, f64), _: u8) -> f64 {
    shape.scale(w * h, Vec::new())
}
";

fn read(source: &str) -> FileItems {
    read_rust(source, "probe", &[]).expect("a small source reads")
}

/// Each parameter as `function.name @place written [uses]`.
fn listed(items: &FileItems) -> Vec<String> {
    items
        .parameters()
        .expect("the Rust reader reads parameters")
        .iter()
        .map(|one| {
            let function = one.function().to_string();
            let function = function.rsplit(' ').next().unwrap_or_default().to_owned();
            format!(
                "{function}{} @{}{}{} `{}` {:?}",
                one.symbol().name(),
                one.position(),
                if one.receiver() { " receiver" } else { "" },
                if one.rest() { " rest" } else { "" },
                one.written(),
                one.uses()
            )
        })
        .collect()
}

#[test]
fn each_parameter_a_name_binds_is_kept_under_its_function_with_its_type_as_written() {
    assert_eq!(
        listed(&read(SOURCE)),
        [
            "impl#[Shape]scale().self @0 receiver `&self` []",
            "impl#[Shape]scale().by @1 `by: f64` [5, 6, 7]",
            "impl#[Shape]scale().into @2 `mut into: Vec<f64>` [5]",
            "area().shape @0 `shape: &Shape` [12]",
        ],
        "a pattern that binds several names, or none, is no one parameter, and \
         a name bound again by `let` is still read as the parameter's, the \
         syntax keeping no scope of its own"
    );
}

#[test]
fn a_call_keeps_the_name_it_calls_whether_a_value_comes_before_it_and_its_arguments() {
    let items = read(SOURCE);

    let calls: Vec<(usize, &str, bool, usize)> = items
        .calls()
        .iter()
        .map(|call| {
            (
                call.line(),
                call.name(),
                call.receiver(),
                call.arguments().len(),
            )
        })
        .collect();

    assert_eq!(
        calls,
        [
            (5, "push", true, 1),
            (12, "scale", true, 2),
            (12, "new", false, 0)
        ]
    );
    assert!(
        items.calls()[1]
            .arguments()
            .iter()
            .all(|argument| *argument == Argument::Positional)
    );
}

#[test]
fn a_calls_value_binds_the_receiver_and_its_arguments_the_parameters_in_their_places() {
    let items = read(SOURCE);
    let parameters = items
        .parameters()
        .expect("the Rust reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("scale()."))
        .collect();
    let call = &items.calls()[1];

    let names: Vec<String> = bound(call, &scale)
        .iter()
        .map(|one| one.symbol().name().as_str().to_owned())
        .collect();

    assert_eq!(names, ["self", "by", "into"]);
}

#[test]
fn a_parameter_is_placed_by_its_names_line_and_column_in_each_unit_an_indexer_counts() {
    let items = read("fn f(/*😀*/ x: u8) -> u8 { x }\n");
    let parameters = items
        .parameters()
        .expect("the Rust reader reads parameters");
    let [x] = parameters else {
        panic!("one parameter");
    };

    assert_eq!(x.name().line(), 1);
    assert!(x.name().starts_at(14) || x.name().starts_at(12) || x.name().starts_at(11));
    assert!(!x.name().starts_at(13));
    assert_eq!(x.uses(), [1]);
}
