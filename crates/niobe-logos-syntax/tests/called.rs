// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The calls Swift, Objective-C and PHP read: what each is written on, the
//! name it calls by, how its arguments bind, and the paths it is looked for
//! by, the likeliest first; and how many of them reach one function, none
//! or several. Every expectation is worked out by hand from the source.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::{
    Argument, FileItems, Language, Languages, ObjectiveC, Php, ReadFile, Reading, Surroundings,
    Swift,
};

fn read(language: &dyn Language, path: &str, source: &str) -> (RepoPath, FileItems) {
    let path = RepoPath::new(path).expect("a path inside the repository");
    let place = language.place(&path, &Surroundings::new("probe"));
    let items = language
        .read(source, &place, Reading::Whole)
        .expect("a small source reads");
    (path, items)
}

/// Each call as `line name(arguments) <- receiver`, its arguments `_` by
/// place, `name:` by name and `...` spread, beside the paths its use is
/// looked for by, each `rule:segment/segment`.
fn calls(items: &FileItems) -> Vec<String> {
    items
        .calls()
        .iter()
        .zip(items.references())
        .map(|(call, reference)| {
            let arguments: Vec<String> = call
                .arguments()
                .iter()
                .map(|argument| match argument {
                    Argument::Positional => "_".to_owned(),
                    Argument::Keyword(name) => format!("{name}:"),
                    Argument::Spread => "...".to_owned(),
                })
                .collect();
            let candidates: Vec<String> = reference
                .candidates()
                .iter()
                .map(|candidate| {
                    format!(
                        "{}:{}",
                        candidate.rule().name(),
                        candidate.path().segments().join("/")
                    )
                })
                .collect();
            format!(
                "{} {}({}){} {}",
                call.line(),
                call.name(),
                arguments.join(","),
                if call.receiver() { " <-" } else { "" },
                candidates.join(" ")
            )
        })
        .collect()
}

/// How many of the uses of `files` reach one function, none, and more than
/// one.
fn reached(files: &[(RepoPath, FileItems)]) -> (usize, usize, usize) {
    let read: Vec<ReadFile<'_>> = files
        .iter()
        .map(|(path, items)| ReadFile { path, items })
        .collect();
    let resolution = Languages::built_in().resolve(&read);
    (
        resolution.resolved().len(),
        resolution.unresolved(),
        resolution.ambiguous(),
    )
}

const SWIFT: &str = "struct Square {
    func move(to place: Int) {}
    func move(by offset: Int) {}
    func area() -> Int {
        move(to: 1)
        return 0
    }
    let cached = area()
}
func report(_ square: Square) {
    square.move(2)
    square.move(at: 3)
    Square.make { }
    print(\"x\")
}
";

#[test]
fn a_swift_call_is_looked_for_by_its_name_and_labels_and_a_bare_one_in_its_type_first() {
    let file = read(&Swift, "Sources/Shapes/Square.swift", SWIFT);
    assert_eq!(
        calls(&file.1),
        [
            "5 move(_) self-attribute:Shapes/Square/move(to:) called-name:move(to:)",
            "8 area() self-attribute:Shapes/Square/area() called-name:area()",
            "11 move(_) <- type-and-method:square/move(_:) called-name:move(_:)",
            "12 move(_) <- type-and-method:square/move(at:) called-name:move(at:)",
            "13 make(_) <- type-and-method:Square/make(_:) called-name:make(_:)",
            "14 print(_) called-name:print(_:)",
        ]
    );
    assert_eq!(
        reached(&[file]),
        (2, 3, 1),
        "`move(to:)` and `area()` reach their methods; `move(2)`, written \
         without a label, may be either `move`, and `move(at:)` neither, \
         its label being neither's; `make` and `print` are no \
         function of the file"
    );
}

const OBJC: &str = "#import <Foundation/Foundation.h>
@implementation Square
- (void)moveTo:(int)x by:(int)y {}
- (int)area {
    [self moveTo:1 by:2];
    return width(self);
}
@end
@implementation Circle
- (int)area { return 0; }
@end
int report(id shape) {
    NSLog(@\"%d %d\", 1, 2);
    return [shape area];
}
";

#[test]
fn an_objective_c_message_is_looked_for_by_its_selector_and_a_c_call_by_its_name() {
    let file = read(&ObjectiveC, "Shapes.m", OBJC);
    assert_eq!(
        calls(&file.1),
        [
            "5 moveTo:by:(_,_) <- self-attribute:Square/moveTo:by: called-name:moveTo:by:",
            "6 width(_) called-name:width",
            "13 NSLog(_,_,_) called-name:NSLog",
            "14 area() <- type-and-method:shape/area called-name:area",
        ]
    );
    assert_eq!(
        reached(&[file]),
        (1, 2, 1),
        "`moveTo:by:` reaches its method; `width` and `NSLog` are no \
         function of the file; `area` is both `Square`'s and `Circle`'s"
    );
}

const PHP: &str = "<?php
class Square {
    public function scale(int $by, int ...$more) {}
    public function grow() {
        $this->scale(by: 2);
        self::scale(1, ...[2, 3]);
        return new Square();
    }
}
function report($s) {
    $s->SCALE(1, 2, 3);
    Circle::make();
    $f = strlen(...);
}
";

#[test]
fn a_php_call_is_looked_for_by_its_name_with_case_ignored_and_a_new_by_its_type_alone() {
    let file = read(&Php, "Square.php", PHP);
    assert_eq!(
        calls(&file.1),
        [
            "5 scale($by:) <- self-attribute:Square/scale called-name:scale",
            "6 scale(_,...) self-attribute:Square/scale called-name:scale",
            "7 __construct() type-and-method:Square/__construct",
            "11 SCALE(_,_,_) <- called-name:scale",
            "12 make() type-and-method:Circle/make called-name:make",
        ],
        "`strlen(...)` makes a closure of the function and calls nothing"
    );
    assert_eq!(
        reached(&[file]),
        (3, 2, 0),
        "each `scale` reaches the method; `Square` declares no constructor and \
         `make` is no function of the file"
    );
}
