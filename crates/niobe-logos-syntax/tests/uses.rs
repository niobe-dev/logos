// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The rules a use is resolved by, on small crates written for each case.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::link::Known;
use niobe_logos_core::{NodeId, RepoPath};
use niobe_logos_syntax::{FileItems, ReadFile, Resolution, read_rust, resolve};

/// A file of a crate: its path, package, module and source.
struct Source<'a> {
    path: &'a str,
    package: &'a str,
    module: &'a [&'a str],
    text: &'a str,
}

fn resolved(sources: &[Source<'_>]) -> Resolution {
    let files: Vec<(RepoPath, FileItems)> = sources
        .iter()
        .map(|source| {
            let items = read_rust(source.text, source.package, source.module)
                .expect("a small source reads");
            (RepoPath::new(source.path).expect("a test path"), items)
        })
        .collect();
    let read: Vec<ReadFile<'_>> = files
        .iter()
        .map(|(path, items)| ReadFile { path, items })
        .collect();
    resolve(&read)
}

fn one_file(text: &str) -> Resolution {
    resolved(&[Source {
        path: "src/lib.rs",
        package: "probe",
        module: &[],
        text,
    }])
}

/// Each use as `from -> to (rule)`, the package's prefix left off.
fn uses(resolution: &Resolution) -> Vec<String> {
    let cell = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str().to_owned(),
        NodeId::Symbol(symbol) => {
            let written = symbol.to_string();
            written
                .split_once(" . ")
                .map_or(written.clone(), |(_, descriptors)| descriptors.to_owned())
        }
    };
    resolution
        .resolved()
        .iter()
        .map(|resolved| {
            let used = resolved.used();
            let rule = match &used.known {
                Known::BestEffort(label) => label.as_str().to_owned(),
                Known::Exact => "exact".to_owned(),
            };
            format!("{} -> {} ({rule})", cell(&used.from), cell(&used.to))
        })
        .collect()
}

#[test]
fn a_path_through_another_crates_library_name_reaches_that_crate() {
    let resolution = resolved(&[
        Source {
            path: "a/src/lib.rs",
            package: "probe-core",
            module: &[],
            text: "pub fn shared() {}\npub struct Thing;\n",
        },
        Source {
            path: "b/src/lib.rs",
            package: "probe-cli",
            module: &[],
            text: "use probe_core::Thing;\nfn run(_: Thing) { probe_core::shared(); }\n",
        },
    ]);
    assert_eq!(
        uses(&resolution),
        [
            "b/src/lib.rs -> Thing# (use-declaration)",
            "run(). -> Thing# (imported-name)",
            "run(). -> shared(). (other-crate)",
        ]
    );
}

#[test]
fn a_path_call_reaches_the_method_of_the_type_the_path_names() {
    let resolution = one_file(
        "mod a { pub struct Same; impl Same { pub fn new() {} } }\nmod b { pub struct Same; impl Same { pub fn new() {} } }\nfn make() { b::Same::new(); }\n",
    );
    assert!(
        uses(&resolution).contains(&"make(). -> b/impl#[Same]new(). (type-and-method)".to_owned()),
        "{:?}",
        uses(&resolution)
    );
}

#[test]
fn an_import_of_a_name_both_a_module_and_a_function_have_is_ambiguous() {
    let resolution = one_file("mod a { pub mod thing {} pub fn thing() {} }\nuse a::thing;\n");
    assert_eq!(uses(&resolution), Vec::<String>::new());
    assert_eq!(resolution.ambiguous(), 1);
}

#[test]
fn a_path_call_reaches_the_inherent_method_before_a_traits() {
    let resolution = one_file(
        "struct Unit;\ntrait Area { fn area(&self); }\nimpl Area for Unit { fn area(&self) {} }\nimpl Unit { fn area(&self) {} }\nfn go(unit: Unit) { Unit::area(&unit); }\n",
    );
    assert!(
        uses(&resolution).contains(&"go(). -> impl#[Unit]area(). (type-and-method)".to_owned()),
        "{:?}",
        uses(&resolution)
    );
}

#[test]
fn a_path_call_reaches_a_traits_method_where_no_inherent_one_has_the_name() {
    let resolution = one_file(
        "struct Unit;\ntrait Area { fn area(&self); }\nimpl Area for Unit { fn area(&self) {} }\nfn go(unit: Unit) { Unit::area(&unit); }\n",
    );
    assert!(
        uses(&resolution)
            .contains(&"go(). -> impl#[Unit][Area]area(). (type-and-method)".to_owned()),
        "{:?}",
        uses(&resolution)
    );
}

#[test]
fn an_item_declared_in_a_body_shadows_the_modules_and_is_left_unresolved() {
    let resolution =
        one_file("fn helper() {}\nfn outer() {\n    fn helper() {}\n    helper();\n}\n");
    assert_eq!(uses(&resolution), Vec::<String>::new());
    assert_eq!(resolution.unresolved(), 1);
}

#[test]
fn an_import_in_a_body_reaches_what_it_names() {
    let resolution = one_file(
        "mod deep { pub fn under() {} }\nfn outer() {\n    use crate::deep::under as below;\n    below();\n}\n",
    );
    assert_eq!(
        uses(&resolution),
        [
            "outer(). -> deep/under(). (use-declaration)",
            "outer(). -> deep/under(). (imported-name)",
        ]
    );
}

#[test]
fn a_self_in_a_use_list_imports_the_module_it_follows() {
    let resolution = one_file(
        "mod shapes { pub fn round() {} }\nuse self::shapes::{self};\nfn go() { shapes::round(); }\n",
    );
    assert_eq!(
        uses(&resolution),
        [
            "src/lib.rs -> shapes/ (use-declaration)",
            "go(). -> shapes/round(). (imported-name)",
        ]
    );
}

#[test]
fn a_module_sees_nothing_of_the_scope_it_is_written_in() {
    let resolution = one_file("fn top() {}\nmod inside { fn call() { top(); } }\n");
    assert_eq!(uses(&resolution), Vec::<String>::new());
}

#[test]
fn imports_that_name_each_other_end_unresolved() {
    let resolution = one_file("use b as a;\nuse a as b;\nfn go() { a(); b::c(); }\n");
    assert_eq!(uses(&resolution), Vec::<String>::new());
    assert!(resolution.unresolved() >= 2);
}

#[test]
fn a_use_of_the_standard_library_is_unresolved_and_counted() {
    let resolution =
        one_file("use std::fmt;\nfn go(_: fmt::Formatter<'_>) -> String { String::new() }\n");
    assert_eq!(uses(&resolution), Vec::<String>::new());
    assert_eq!(resolution.unresolved(), 4);
}

#[test]
fn a_struct_expression_names_its_type_and_a_declarations_own_name_does_not() {
    let resolution = one_file("struct Point { x: u8 }\nfn origin() -> Point { Point { x: 0 } }\n");
    assert_eq!(
        uses(&resolution),
        [
            "origin(). -> Point# (same-module)",
            "origin(). -> Point# (same-module)",
        ]
    );
}

#[test]
fn a_glob_import_reaches_into_the_module_it_names() {
    let resolution = resolved(&[
        Source {
            path: "src/lib.rs",
            package: "probe",
            module: &[],
            text: "pub mod parts;\nuse parts::*;\nfn go() { piece(); }\n",
        },
        Source {
            path: "src/parts.rs",
            package: "probe",
            module: &["parts"],
            text: "pub fn piece() {}\n",
        },
    ]);
    assert_eq!(
        uses(&resolution),
        [
            "src/lib.rs -> src/parts.rs (use-declaration)",
            "go(). -> parts/piece(). (glob-import)",
        ]
    );
}

#[test]
fn a_struct_expression_closing_a_body_declares_nothing() {
    let resolution = one_file(
        "struct Point { x: u8 }\nfn origin() -> Point {\n    Point { x: 0 }\n}\nfn other() -> Point { origin() }\n",
    );
    assert_eq!(
        uses(&resolution),
        [
            "origin(). -> Point# (same-module)",
            "origin(). -> Point# (same-module)",
            "other(). -> Point# (same-module)",
            "other(). -> origin(). (same-module)",
        ]
    );
}

/// A crate `probe-core` whose root re-exports `Thing` and `make` from the
/// private module holding them by `written`, and a crate using it by `used`.
fn through_a_root(written: &str, used: &str) -> Vec<String> {
    let resolution = resolved(&[
        Source {
            path: "a/src/lib.rs",
            package: "probe-core",
            module: &[],
            text: written,
        },
        Source {
            path: "a/src/inner.rs",
            package: "probe-core",
            module: &["inner"],
            text: "pub struct Thing;\nimpl Thing { pub fn new() -> Self { Thing } }\npub fn make() {}\n",
        },
        Source {
            path: "b/src/lib.rs",
            package: "probe-cli",
            module: &[],
            text: used,
        },
    ]);
    uses(&resolution)
        .into_iter()
        .filter(|used| used.starts_with("b/") || used.starts_with("run()."))
        .collect()
}

#[test]
fn a_name_a_crates_root_re_exports_reaches_the_part_it_is_defined_as() {
    assert_eq!(
        through_a_root(
            "mod inner;\npub use inner::{Thing, make};\n",
            "use probe_core::Thing;\nfn run(_: Thing) { probe_core::make(); Thing::new(); }\n",
        ),
        [
            "b/src/lib.rs -> inner/Thing# (re-export)",
            "run(). -> inner/Thing# (re-export)",
            "run(). -> inner/make(). (re-export)",
            "run(). -> inner/impl#[Thing]new(). (re-export)",
        ]
    );
}

#[test]
fn a_name_re_exported_under_another_reaches_the_part_by_the_new_name_alone() {
    let root = "mod inner;\npub use inner::Thing as Renamed;\n";
    assert_eq!(
        through_a_root(root, "fn run(_: probe_core::Renamed) {}\n"),
        ["run(). -> inner/Thing# (re-export)"]
    );
    assert_eq!(
        through_a_root(root, "fn run(_: probe_core::Thing) {}\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_name_a_glob_re_exports_reaches_the_part_it_is_defined_as() {
    assert_eq!(
        through_a_root(
            "mod inner;\npub use inner::*;\n",
            "fn run(_: probe_core::Thing) { probe_core::make(); }\n",
        ),
        [
            "run(). -> inner/Thing# (re-export)",
            "run(). -> inner/make(). (re-export)",
        ]
    );
}

#[test]
fn a_module_re_exported_is_passed_through_to_what_it_holds() {
    assert_eq!(
        through_a_root(
            "mod inner;\npub mod facade { pub use crate::inner as within; }\n",
            "fn run() { probe_core::facade::within::make(); }\n",
        ),
        ["run(). -> inner/make(). (re-export)"]
    );
}

#[test]
fn a_name_re_exported_twice_over_is_followed_to_the_end() {
    assert_eq!(
        through_a_root(
            "mod inner;\nmod facade { pub use crate::inner::Thing; }\npub use facade::Thing;\n",
            "fn run(_: probe_core::Thing) {}\n",
        ),
        ["run(). -> inner/Thing# (re-export)"]
    );
}

#[test]
fn what_a_function_imports_for_itself_is_not_what_its_module_exports() {
    assert_eq!(
        through_a_root(
            "mod inner;\nfn own() { use inner::Thing; }\n",
            "fn run(_: probe_core::Thing) {}\n",
        ),
        Vec::<String>::new()
    );
}

#[test]
fn re_exports_that_name_each_other_end_unresolved() {
    let resolution = resolved(&[
        Source {
            path: "a/src/lib.rs",
            package: "probe-core",
            module: &[],
            text: "pub mod one { pub use crate::two::Thing; pub use crate::two::*; }\npub mod two { pub use crate::one::Thing; pub use crate::one::*; }\n",
        },
        Source {
            path: "b/src/lib.rs",
            package: "probe-cli",
            module: &[],
            text: "fn run(_: probe_core::one::Thing) {}\n",
        },
    ]);
    assert!(
        !uses(&resolution)
            .iter()
            .any(|used| used.starts_with("run()")),
        "{:?}",
        uses(&resolution)
    );
}

#[test]
fn a_name_written_where_it_is_defined_keeps_the_rule_that_found_it() {
    let resolution = one_file(
        "mod a { pub struct Thing; }\nmod b { pub use crate::a::Thing; }\nfn run(_: a::Thing) {}\n",
    );
    assert!(
        uses(&resolution).contains(&"run(). -> a/Thing# (same-module)".to_owned()),
        "{:?}",
        uses(&resolution)
    );
}

#[test]
fn a_name_imported_from_a_renaming_import_is_exported_under_the_new_name() {
    assert_eq!(
        through_a_root(
            "mod inner;\nuse inner::Thing as Renamed;\npub mod facade { pub use super::Renamed; }\npub use Renamed as Again;\n",
            "fn run(_: probe_core::facade::Renamed, _: probe_core::Again) {}\n",
        ),
        [
            "run(). -> inner/Thing# (re-export)",
            "run(). -> inner/Thing# (re-export)",
        ]
    );
}
