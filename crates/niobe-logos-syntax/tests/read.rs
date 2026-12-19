// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a Rust file's parts are named and hashed by, on small sources
//! written for each case.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::Symbol;
use niobe_logos_syntax::{FileItems, Item, SyntaxError, read_rust};

fn read(source: &str) -> FileItems {
    read_in(source, &[])
}

fn read_in(source: &str, module: &[&str]) -> FileItems {
    read_rust(source, "probe", module).expect("a small source within the limit reads")
}

fn symbol(descriptors: &str) -> Symbol {
    Symbol::parse(&format!("cargo probe . {descriptors}")).expect("the test writes a symbol")
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(descriptors);
    items
        .items()
        .iter()
        .find(|item| item.symbol() == &wanted)
        .unwrap_or_else(|| panic!("`{descriptors}` is read"))
}

fn names(items: &FileItems) -> Vec<String> {
    items
        .items()
        .iter()
        .map(|item| {
            let written = item.symbol().to_string();
            written
                .strip_prefix("cargo probe . ")
                .unwrap_or(&written)
                .to_owned()
        })
        .collect()
}

const ORIGINAL: &str = "\
pub struct Point { pub x: i32 }

pub fn area(side: i32) -> i32 {
    side * side
}

fn private(value: i32) -> i32 {
    value + 1
}

pub mod shapes {
    pub fn round() -> u8 { 1 }
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
pub struct Point {
    pub x : i32,
}



pub fn area( side : i32 )->i32 { /* nor this */ side*side }

fn private(value: i32) -> i32
{
    value + 1 // nor this
}

pub mod shapes { pub fn round() -> u8 {
    1
} }
";

#[test]
fn a_reformat_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    for (old, new) in before.items().iter().zip(after.items()) {
        assert_eq!(
            old.signature_hash(),
            new.signature_hash(),
            "{}",
            old.symbol()
        );
        assert_eq!(old.body_hash(), new.body_hash(), "{}", old.symbol());
        assert_eq!(old.surface_hash(), new.surface_hash(), "{}", old.symbol());
    }
    assert_eq!(before.surface(), after.surface());
}

#[test]
fn one_token_changed_in_a_body_changes_that_body_hash_alone() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("side * side", "side * 2"));
    let (old, new) = (item(&before, "area()."), item(&after, "area()."));
    assert_ne!(old.body_hash(), new.body_hash());
    assert_eq!(old.signature_hash(), new.signature_hash());
    for (old, new) in before.items().iter().zip(after.items()) {
        if old.symbol() != &symbol("area().") {
            assert_eq!(old.body_hash(), new.body_hash(), "{}", old.symbol());
        }
    }
    assert_eq!(before.surface(), after.surface());
}

#[test]
fn a_renamed_item_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let source = "/// Doubles.\n#[inline]\npub fn twice(value: u32) -> u32 {\n    value * 2\n}\n";
    let before = read(source);
    let renamed = read(&source.replace("fn twice", "fn double"));
    let (old, new) = (item(&before, "twice()."), item(&renamed, "double()."));
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&source.replace("value: u32)", "value: u32, by: u32)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "twice().").signature_hash()
    );
    let unmarked = read(&source.replace("#[inline]\n", ""));
    assert_ne!(
        old.signature_hash(),
        item(&unmarked, "twice().").signature_hash()
    );
}

#[test]
fn a_public_signature_changed_changes_the_surface_and_a_private_one_does_not() {
    let before = read(ORIGINAL);
    let public = read(&ORIGINAL.replace("area(side: i32)", "area(side: i64)"));
    let private = read(&ORIGINAL.replace("private(value: i32)", "private(value: i64)"));
    assert_ne!(before.surface(), public.surface());
    assert_ne!(
        item(&before, "area().").signature_hash(),
        item(&public, "area().").signature_hash()
    );
    assert_eq!(before.surface(), private.surface());
    assert_ne!(
        item(&before, "private().").signature_hash(),
        item(&private, "private().").signature_hash()
    );
}

#[test]
fn a_modules_surface_moves_with_its_public_signatures_and_not_its_bodies() {
    let before = read(ORIGINAL);
    let body = read(&ORIGINAL.replace("u8 { 1 }", "u8 { 2 }"));
    let signature = read(&ORIGINAL.replace("round()", "round(turns: u8)"));
    let surface = |items: &FileItems| item(items, "shapes/").surface_hash().copied();
    assert!(surface(&before).is_some());
    assert_eq!(surface(&before), surface(&body));
    assert_ne!(surface(&before), surface(&signature));
    assert_eq!(item(&before, "area().").surface_hash(), None);
}

#[test]
fn an_attribute_above_an_item_is_part_of_its_signature_and_its_span() {
    let plain = read("fn tested() {}\n");
    let marked = read("#[test]\nfn tested() {}\n");
    let (plain, marked) = (item(&plain, "tested()."), item(&marked, "tested()."));
    assert_ne!(plain.signature_hash(), marked.signature_hash());
    assert_eq!(plain.body_hash(), marked.body_hash());
    assert_eq!(
        (marked.span().first_line(), marked.span().last_line()),
        (1, 2)
    );
}

#[test]
fn an_attribute_is_its_items_across_a_blank_line_and_a_comment() {
    let close = read("#[inline]\nfn marked() {}\n");
    let apart = read("#[inline]\n\n// A note.\n\nfn marked() {}\n");
    let (close, apart) = (item(&close, "marked()."), item(&apart, "marked()."));
    assert_eq!(close.signature_hash(), apart.signature_hash());
    assert_eq!(apart.span().first_line(), 1);
}

#[test]
fn an_attribute_on_a_public_item_is_part_of_the_surface() {
    let plain = read("pub fn open() {}\n");
    let marked = read("#[deprecated]\npub fn open() {}\n");
    assert_ne!(plain.surface(), marked.surface());
    let private = read("#[deprecated]\nfn open() {}\n");
    assert_eq!(read("fn open() {}\n").surface(), private.surface());
}

#[test]
fn a_public_method_moved_to_another_type_or_a_trait_implemented_changes_the_surface() {
    let types = "pub struct One;\npub struct Two;\n";
    let on_one = read(&format!(
        "{types}impl One {{\n    pub fn get(&self) {{}}\n}}\n"
    ));
    let on_two = read(&format!(
        "{types}impl Two {{\n    pub fn get(&self) {{}}\n}}\n"
    ));
    assert_ne!(on_one.surface(), on_two.surface());
    let private = read(&format!("{types}impl One {{\n    fn get(&self) {{}}\n}}\n"));
    assert_eq!(read(types).surface(), private.surface());
    let shown = read(&format!(
        "{types}impl std::fmt::Display for One {{\n    fn fmt(&self) {{}}\n}}\n"
    ));
    assert_ne!(read(types).surface(), shown.surface());
}

#[test]
fn a_blank_line_parts_a_comment_from_the_item_below_it() {
    let items = read("/// Its doc.\n#[inline]\nfn near() {}\n\n// Loose.\n\nfn far() {}\n");
    let near = item(&items, "near().");
    let far = item(&items, "far().");
    assert_eq!((near.span().first_line(), near.span().last_line()), (1, 3));
    assert_eq!((far.span().first_line(), far.span().last_line()), (7, 7));
}

#[test]
fn an_inner_doc_comment_belongs_to_the_file_and_not_the_first_item() {
    let items = read("//! The crate.\nfn first() {}\n");
    let first = item(&items, "first().");
    assert_eq!(first.span().first_line(), 2);
}

#[test]
fn a_raw_identifier_is_named_without_its_prefix() {
    let items = read("fn r#match() {}\n");
    assert_eq!(names(&items), ["match()."]);
}

#[test]
fn a_trait_impl_names_its_methods_by_the_self_type_and_the_trait_with_its_arguments() {
    let items = read(
        "struct Wide;\nimpl std::convert::From<u8> for Wide {\n    fn from(_: u8) -> Self { Wide }\n}\n",
    );
    assert_eq!(names(&items), ["Wide#", "impl#[Wide][`From<u8>`]from()."]);
}

#[test]
fn a_self_type_written_through_super_is_named_from_the_crate() {
    let items = read_in("impl super::Outer {\n    fn up(&self) {}\n}\n", &["a", "b"]);
    assert_eq!(names(&items), ["a/b/impl#[`crate::a::Outer`]up()."]);
}

#[test]
fn a_self_type_is_spaced_as_rust_analyzer_spaces_it() {
    let items = read("impl Pair< u8 ,u8 > {\n    fn left(&self) {}\n}\n");
    assert_eq!(names(&items), ["impl#[`Pair<u8, u8>`]left()."]);
}

#[test]
fn a_method_is_held_by_where_its_impl_is_written() {
    let items = read(
        "struct Held;\nmod elsewhere {\n    impl super::Held {\n        fn here(&self) {}\n    }\n}\n",
    );
    let method = item(&items, "elsewhere/impl#[`crate::Held`]here().");
    assert_eq!(method.parent(), Some(&symbol("elsewhere/")));
}

#[test]
fn what_is_written_inside_a_function_body_is_not_a_part() {
    let items = read("fn outer() {\n    fn inner() {}\n    struct Local;\n}\n");
    assert_eq!(names(&items), ["outer()."]);
}

#[test]
fn a_name_written_twice_in_a_file_is_listed_as_a_duplicate_and_read_once() {
    let items = read("#[cfg(unix)]\nfn twice() {}\n#[cfg(windows)]\nfn twice() {}\n");
    assert_eq!(names(&items), ["twice()."]);
    assert_eq!(items.duplicates(), [symbol("twice().")]);
    assert_eq!(item(&items, "twice().").span().first_line(), 1);
}

#[test]
fn modules_nested_past_the_deepest_symbol_are_counted_and_not_read() {
    let depth = 80;
    let source = format!(
        "{}fn bottom() {{}}{}",
        "mod m { ".repeat(depth),
        " }".repeat(depth)
    );
    let items = read(&source);
    assert!(items.unnamed() > 0);
    assert!(items.items().len() < depth);
}

#[test]
fn a_file_past_the_largest_read_is_refused() {
    let source = " ".repeat(16 * 1024 * 1024 + 1);
    assert!(matches!(
        read_rust(&source, "probe", &[]),
        Err(SyntaxError::TooLarge)
    ));
}

#[test]
fn a_package_name_that_cannot_be_in_a_symbol_is_refused() {
    assert!(matches!(
        read_rust("fn a() {}", "two words", &[]),
        Err(SyntaxError::Name(_))
    ));
}

#[test]
fn a_comma_before_a_closing_paren_is_a_change_since_it_can_make_a_tuple() {
    let one = read("type One = (u8);\n");
    let tuple = read("type One = (u8,);\n");
    assert_ne!(
        item(&one, "One#").signature_hash(),
        item(&tuple, "One#").signature_hash()
    );
}

#[test]
fn a_comma_before_a_closing_brace_or_bracket_is_no_change() {
    let bare = read("const LIST: [u8; 1] = [1];\nenum Kind { A }\n");
    let trailing = read("const LIST: [u8; 1] = [1,];\nenum Kind { A, }\n");
    assert_eq!(
        item(&bare, "Kind#").signature_hash(),
        item(&trailing, "Kind#").signature_hash()
    );
    assert_eq!(bare.surface(), trailing.surface());
}

#[test]
fn a_body_changed_inside_a_public_module_leaves_the_files_surface_as_it_was() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("u8 { 1 }", "u8 { 2 }"));
    assert_eq!(before.surface(), after.surface());
}

#[test]
fn a_public_signature_changed_inside_a_public_module_changes_the_files_surface() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("round()", "round(turns: u8)"));
    assert_ne!(before.surface(), after.surface());
}

#[test]
fn a_default_method_body_changed_in_a_public_trait_leaves_the_surface_as_it_was() {
    let trait_with =
        |body: &str| format!("pub trait Sized {{\n    fn size(&self) -> u8 {{ {body} }}\n}}\n");
    let before = read(&trait_with("1"));
    let after = read(&trait_with("2"));
    let signature = read(&trait_with("1").replace("&self", "&mut self"));
    assert_eq!(before.surface(), after.surface());
    assert_ne!(before.surface(), signature.surface());
}

const CHANGED: &str = "\
pub fn first() -> u8 {
    1
}

pub mod inner {
    pub fn a() {}

    pub fn b() {
        fn nested() {}
        nested()
    }
}

use std::fmt;
";

fn holding(ranges: &[(usize, usize)]) -> (Vec<String>, bool) {
    let items = read(CHANGED);
    let holding = items.holding(ranges);
    let names = holding
        .items()
        .iter()
        .map(|item| item.symbol().to_string())
        .collect();
    (names, holding.outside())
}

fn probe(descriptors: &[&str]) -> Vec<String> {
    descriptors.iter().map(|d| symbol(d).to_string()).collect()
}

#[test]
fn lines_in_two_parts_are_held_by_each_part_and_not_by_the_one_around_both() {
    assert_eq!(
        holding(&[(1, 3), (6, 6)]),
        (probe(&["first().", "inner/a()."]), false)
    );
    assert_eq!(
        holding(&[(6, 6), (8, 11)]),
        (probe(&["inner/a().", "inner/b()."]), false)
    );
}

#[test]
fn a_part_inside_another_part_held_gives_way_to_it() {
    assert_eq!(holding(&[(9, 10)]), (probe(&["inner/b()."]), false));
    assert_eq!(holding(&[(6, 6)]), (probe(&["inner/a()."]), false));
    assert_eq!(holding(&[(6, 6), (5, 5)]), (probe(&["inner/"]), false));
    assert_eq!(holding(&[(9, 9), (12, 12)]), (probe(&["inner/"]), false));
}

#[test]
fn a_line_no_part_holds_is_said_beside_the_parts_that_hold_the_others() {
    assert_eq!(holding(&[(3, 6)]), (probe(&["first().", "inner/"]), true));
    assert_eq!(holding(&[(14, 14)]), (Vec::new(), true));
    assert_eq!(holding(&[(14, 99)]), (Vec::new(), true));
    assert_eq!(holding(&[]), (Vec::new(), false));
}
