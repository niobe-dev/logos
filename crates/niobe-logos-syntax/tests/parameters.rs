// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A function's parameters, the calls a file makes and the arguments they
//! bind, as the Rust reader reads them.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::{
    Argument, FileItems, Language, Parameter, Python, Reading, Surroundings, bound, read_rust,
};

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

const PYTHON: &str = "\
class Shape:
    def scale(self, by, *rest, into=None, **more):
        into.append(by)
        return self.size

    @staticmethod
    def make(side: int = 1):
        return Shape(side)


def area(shape, width):
    def inner(width):
        return width
    return shape.scale(width, 2, into=[])
";

fn python(source: &str) -> FileItems {
    let path = RepoPath::new("probe.py").expect("a path inside the repository");
    let place = Python.place(&path, &Surroundings::new("probe"));
    Python
        .read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_python_functions_parameters_are_its_names_the_first_a_methods_receiver() {
    assert_eq!(
        listed(&python(PYTHON)),
        [
            "probe/Shape#scale().self @0 receiver `self` [4]",
            "probe/Shape#scale().by @1 `by` [3]",
            "probe/Shape#scale().rest @2 rest `*rest` []",
            "probe/Shape#scale().into @3 `into=None` [3]",
            "probe/Shape#scale().more @4 `**more` []",
            "probe/Shape#make().side @0 `side: int = 1` [8]",
            "probe/area().shape @0 `shape` [14]",
            "probe/area().width @1 `width` [14]",
            "probe/area().inner().width @0 `width` [13]",
        ],
        "a static method takes no instance, and a name an inner function binds \
         again is that function's parameter"
    );
}

#[test]
fn a_python_calls_keyword_binds_the_parameter_of_its_name() {
    let items = python(PYTHON);
    let parameters = items
        .parameters()
        .expect("the Python reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("scale()."))
        .collect();
    let call = items
        .calls()
        .iter()
        .find(|call| call.name() == "scale")
        .expect("the call to scale is read");

    let names: Vec<String> = bound(call, &scale)
        .iter()
        .map(|one| one.symbol().name().as_str().to_owned())
        .collect();

    assert_eq!(
        call.arguments(),
        [
            Argument::Positional,
            Argument::Positional,
            Argument::Keyword("into".to_owned())
        ]
    );
    assert_eq!(names, ["self", "by", "rest", "into"]);
}
