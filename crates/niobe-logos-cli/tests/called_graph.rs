// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The calls of Swift, Objective-C and PHP, which Logos reads on the syntax
//! tier alone, joined to the functions they name and to the parameters
//! their arguments bind, best effort and labelled by the rule that found
//! each. Every expected call and value passed is worked out by hand from
//! the sources below.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::HashMap;

use niobe_logos_cli::graph::{self, File, Graph};
use niobe_logos_core::{Known, LinkKind, NodeId, RepoPath, Sha256};
use niobe_logos_syntax::{
    FileItems, Language, Languages, ObjectiveC, Php, Reading, Surroundings, Swift,
};

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

/// The graph of `sources`, each a path and its text read in `language`
/// with no compiler beside it.
fn graph_of(language: &dyn Language, sources: &[(&str, &str)]) -> Graph {
    let read: Vec<Read> = sources
        .iter()
        .map(|(written, text)| {
            let path = RepoPath::new(written).expect("a path the test writes is one");
            let place = language.place(&path, &Surroundings::new("demo"));
            let items = language
                .read(text, &place, Reading::Whole)
                .expect("the source parses");
            Read {
                path,
                content: Sha256::of(text.as_bytes()),
                items,
            }
        })
        .collect();
    let files: Vec<File<'_>> = read
        .iter()
        .map(|file| File {
            path: &file.path,
            content: file.content,
            items: &file.items,
        })
        .collect();
    graph::build(&files, &HashMap::new(), &Languages::built_in()).expect("a graph")
}

/// Each use of `kind` as `from -> to`, `prefix` left off both, with the
/// label it is known by, in the order the graph holds them.
fn joined(graph: &Graph, kind: LinkKind, prefix: &str) -> Vec<String> {
    let short = |id: &NodeId| id.to_string().replace(prefix, "");
    graph
        .uses()
        .iter()
        .filter(|one| one.kind == kind)
        .map(|one| {
            let label = match &one.known {
                Known::BestEffort(label) => label.as_str().to_owned(),
                Known::Exact => "exact".to_owned(),
            };
            format!("{} -> {} [{label}]", short(&one.from), short(&one.to))
        })
        .collect()
}

const SQUARE_SWIFT: &str = "struct Square {
    var side: Int

    func scaled(by factor: Int, plus extra: Int) -> Int {
        return side * factor + extra
    }

    func area() -> Int {
        return scaled(by: side, plus: 0)
    }

    func grown(_ amount: Int) -> Int {
        return self.scaled(by: amount, plus: 1)
    }

    func move(to place: Int) -> Int { place }
    func move(by offset: Int) -> Int { offset }
}
";

const REPORT_SWIFT: &str = "func animate(duration: Int, completion: () -> Void) {
    completion()
}

func total(_ values: Int...) -> Int {
    return values.count
}

func report(_ square: Square) -> Int {
    animate(duration: 2) {
        print(\"done\")
    }
    _ = total(1, 2, 3)
    _ = square.move(by: 4)
    return square.grown(3)
}
";

/// `area` calls `scaled(by:plus:)` bare and `grown` on `self`, each found
/// among `Square`'s own methods first. `report` calls `animate` with a
/// trailing closure, written without the label `completion`, so its labels
/// match loosely; it calls `move(by:)`, which its label tells from
/// `move(to:)`, and `grown`, on a value whose type is not worked out, found
/// as the one function of those names and labels. `completion()`, `print`
/// and `total` with three values, whose labels no function has, reach
/// nothing.
#[test]
fn a_swift_call_reaches_the_function_its_name_and_labels_name_and_passes_by_place() {
    let graph = graph_of(
        &Swift,
        &[
            ("Sources/Shapes/Square.swift", SQUARE_SWIFT),
            ("Sources/Shapes/Report.swift", REPORT_SWIFT),
        ],
    );
    let prefix = "swift . . Shapes/";
    assert_eq!(
        joined(&graph, LinkKind::Calls, prefix),
        [
            "Square#area(). -> Square#scaled(by-plus). [self-attribute]",
            "Square#grown(_). -> Square#scaled(by-plus). [self-attribute]",
            "report(_). -> animate(duration-completion). [called-name]",
            "report(_). -> Square#move(by). [called-name]",
            "report(_). -> Square#grown(_). [called-name]",
        ]
    );
    assert_eq!(
        joined(&graph, LinkKind::Passes, prefix),
        [
            "Square#area(). -> Square#scaled(by-plus).(factor) [self-attribute]",
            "Square#area(). -> Square#scaled(by-plus).(extra) [self-attribute]",
            "Square#grown(_). -> Square#scaled(by-plus).(factor) [self-attribute]",
            "Square#grown(_). -> Square#scaled(by-plus).(extra) [self-attribute]",
            "report(_). -> animate(duration-completion).(duration) [called-name]",
            "report(_). -> animate(duration-completion).(completion) [called-name]",
            "report(_). -> Square#move(by).(offset) [called-name]",
            "report(_). -> Square#grown(_).(amount) [called-name]",
        ]
    );
}

const SHAPES_M: &str = "#import <Foundation/Foundation.h>

static int doubled(int value) {
    return value * 2;
}

@implementation Square
- (int)scaledBy:(int)factor plus:(int)extra {
    return doubled(factor) + extra;
}
- (int)area {
    return [self scaledBy:2 plus:0];
}
+ (Square *)make {
    return [[Square alloc] init];
}
@end

@implementation Report
- (int)report:(Square *)square {
    NSLog(@\"%d\", 1);
    [Square make];
    return [square scaledBy:3 plus:4];
}
@end
";

/// `scaledBy:plus:` calls the C function `doubled`; `area` sends
/// `scaledBy:plus:` to `self`, found among `Square`'s own methods;
/// `report:` sends `make` to the class `Square`, found among its methods,
/// and `scaledBy:plus:` to a value, found as the one method of that
/// selector. `alloc`, `init` and `NSLog` are no method of the files.
#[test]
fn an_objective_c_message_reaches_the_method_its_selector_names_and_passes_by_place() {
    let graph = graph_of(&ObjectiveC, &[("Shapes.m", SHAPES_M)]);
    let prefix = "objc . . ";
    assert_eq!(
        joined(&graph, LinkKind::Calls, prefix),
        [
            "Square#`scaledBy:plus:`(). -> `$anonymous_namespace_Shapes.m`/doubled(). [called-name]",
            "Square#area(). -> Square#`scaledBy:plus:`(). [self-attribute]",
            "Report#`report:`(). -> Square#make(). [type-and-method]",
            "Report#`report:`(). -> Square#`scaledBy:plus:`(). [called-name]",
        ]
    );
    assert_eq!(
        joined(&graph, LinkKind::Passes, prefix),
        [
            "Square#`scaledBy:plus:`(). -> `$anonymous_namespace_Shapes.m`/doubled().(value) [called-name]",
            "Square#area(). -> Square#`scaledBy:plus:`().(factor) [self-attribute]",
            "Square#area(). -> Square#`scaledBy:plus:`().(extra) [self-attribute]",
            "Report#`report:`(). -> Square#`scaledBy:plus:`().(factor) [called-name]",
            "Report#`report:`(). -> Square#`scaledBy:plus:`().(extra) [called-name]",
        ]
    );
}

const SQUARE_PHP: &str = "<?php
namespace App;

class Square {
    public function __construct(private int $side) {}

    public function scaled(int $factor, int $extra = 0): int {
        return $this->side * $factor + $extra;
    }

    public function area(): int {
        return $this->scaled(extra: 1, factor: $this->side);
    }

    public static function make(int ...$sides): Square {
        return new Square(...$sides);
    }
}
";

const REPORT_PHP: &str = "<?php
namespace App;

function report(Square $square, array $sides): int {
    $made = Square::make(1, 2);
    $copy = new Square(3);
    strlen('x');
    return $square->scaled(2) + total(...$sides);
}

function total(int ...$values): int {
    return count($values);
}
";

/// `area` calls `scaled` on `$this`, its named arguments binding by name;
/// `make` makes a `Square` from a spread, which binds no parameter by its
/// place. `report` calls `make` on the type, both values taken by its rest
/// parameter, constructs a `Square` with one value, calls `scaled` on a
/// value, found as the one method of that name, and `total` with a spread.
/// `strlen` and `count` are no function of the files.
#[test]
fn a_php_call_reaches_the_function_its_name_names_and_binds_named_arguments_by_name() {
    let graph = graph_of(
        &Php,
        &[
            ("src/Square.php", SQUARE_PHP),
            ("src/report.php", REPORT_PHP),
        ],
    );
    let prefix = "composer . . App/";
    assert_eq!(
        joined(&graph, LinkKind::Calls, prefix),
        [
            "Square#area(). -> Square#scaled(). [self-attribute]",
            "Square#make(). -> Square#__construct(). [type-and-method]",
            "report(). -> Square#make(). [type-and-method]",
            "report(). -> Square#__construct(). [type-and-method]",
            "report(). -> Square#scaled(). [called-name]",
            "report(). -> total(). [called-name]",
        ]
    );
    assert_eq!(
        joined(&graph, LinkKind::Passes, prefix),
        [
            "Square#area(). -> Square#scaled().($extra) [self-attribute]",
            "Square#area(). -> Square#scaled().($factor) [self-attribute]",
            "report(). -> Square#make().($sides) [type-and-method]",
            "report(). -> Square#make().($sides) [type-and-method]",
            "report(). -> Square#__construct().($side) [type-and-method]",
            "report(). -> Square#scaled().($factor) [called-name]",
        ]
    );
}
