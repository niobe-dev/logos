// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Reading a file four times as long, and resolving its uses, takes about
//! four times as long, for
//! each shape of file that a reader going back over what it read would
//! take sixteen times as long on.
//!
//! Timed only in an optimised build, where the ratio measures the reader
//! rather than the debug build's overhead and the binaries built beside it:
//! `cargo test --release -p niobe-logos-syntax --test linear`.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::sync::Mutex;
use std::time::{Duration, Instant};

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::{ReadFile, read_rust, resolve};

/// How many items the shorter file of each pair holds.
const BASE: usize = 3_000;

/// The ratio a linear reader stays well under; a quadratic one takes 16.
const MOST: f64 = 8.0;

/// Held while a test times, so the tests of this binary take turns rather
/// than share the cores they are timed on.
static TURN: Mutex<()> = Mutex::new(());

fn fastest_read(source: &str) -> Duration {
    (0..11)
        .map(|_| {
            let started = Instant::now();
            let items = read_rust(source, "timed", &["m"]).expect("a timed source reads");
            let path = RepoPath::new("src/m.rs").expect("a test path");
            let resolution = resolve(&[ReadFile {
                path: &path,
                items: &items,
            }]);
            std::hint::black_box((items, resolution));
            started.elapsed()
        })
        .min()
        .expect("eleven readings")
}

fn assert_linear(shape: &str, write: impl Fn(usize) -> String) {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let short = fastest_read(&write(BASE));
    let long = fastest_read(&write(BASE * 4));
    let ratio = long.as_secs_f64() / short.as_secs_f64().max(1e-9);
    assert!(
        ratio < MOST,
        "{shape}: {short:?} for {BASE} and {long:?} for four times as many, a ratio of {ratio:.1}"
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_functions_read_in_linear_time() {
    assert_linear("functions", |count| {
        (0..count)
            .map(|at| {
                format!("/// Doc {at}.\n#[inline]\npub fn f{at}(x: u8) -> u8 {{ x + {at} }}\n")
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_public_trait_of_many_default_methods_reads_in_linear_time() {
    assert_linear("trait methods", |count| {
        let methods: String = (0..count)
            .map(|at| format!("    fn m{at}(&self) -> u8 {{ {at} }}\n"))
            .collect();
        format!("pub trait Many {{\n{methods}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_impl_blocks_read_in_linear_time() {
    assert_linear("impl blocks", |count| {
        (0..count)
            .map(|at| format!("impl From<[u8; {at}]> for super::W{at}<u8> {{\n    pub fn from(_: u8) -> Self {{ todo() }}\n}}\n"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn modules_nested_deep_and_many_read_in_linear_time() {
    assert_linear("nested modules", |count| {
        let depth = 40;
        let nest = format!(
            "{}pub fn leaf() {{}}\n{}",
            "pub mod n {\n".repeat(depth),
            "}\n".repeat(depth)
        );
        (0..count / depth)
            .map(|at| format!("pub mod top{at} {{\n{nest}}}\n"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn modules_nested_past_the_deepest_symbol_read_in_linear_time() {
    assert_linear("modules past the deepest", |count| {
        format!(
            "{}fn bottom() {{}}{}",
            "pub mod m { ".repeat(count),
            " }".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_self_type_reads_in_linear_time() {
    assert_linear("a long self type", |count| {
        let arguments = vec!["u8"; count].join(", ");
        format!("impl Wide<{arguments}> {{\n    fn get(&self) {{}}\n}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_attributes_above_one_item_read_in_linear_time() {
    assert_linear("attributes", |count| {
        format!(
            "{}fn marked() {{}}\n",
            "#[allow(dead_code)]\n// Said.\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_name_written_many_times_reads_in_linear_time() {
    assert_linear("duplicates", |count| "fn twice() {}\n".repeat(count));
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_body_of_deep_brackets_reads_in_linear_time() {
    assert_linear("deep brackets", |count| {
        format!(
            "pub fn deep() -> u8 {{ {}0{} }}\n",
            "(".repeat(count),
            ")".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_glob_imports_and_calls_read_in_linear_time() {
    assert_linear("glob imports", |count| {
        let globs: String = (0..count)
            .map(|at| format!("use crate::g{at}::*;\n"))
            .collect();
        let calls: String = (0..count).map(|at| format!("    f{at}();\n")).collect();
        format!("{globs}fn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_imports_and_calls_through_them_read_in_linear_time() {
    assert_linear("imports", |count| {
        let imports: String = (0..count)
            .map(|at| format!("use crate::deep::f{at} as g{at};\n"))
            .collect();
        let calls: String = (0..count).map(|at| format!("    g{at}();\n")).collect();
        let defined: String = (0..count)
            .map(|at| format!("    pub fn f{at}() {{}}\n"))
            .collect();
        format!("{imports}pub mod deep {{\n{defined}}}\nfn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn imports_naming_each_other_in_a_chain_read_in_linear_time() {
    assert_linear("an import chain", |count| {
        let chain: String = (0..count)
            .map(|at| format!("use a{at} as a{};\n", at + 1))
            .collect();
        let calls: String = (0..count).map(|at| format!("    a{at}();\n")).collect();
        format!("{chain}fn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn functions_nested_deep_each_calling_read_in_linear_time() {
    assert_linear("nested function bodies", |count| {
        let open: String = (0..count)
            .map(|at| format!("fn n{at}() {{ use crate::x{at}; called(); "))
            .collect();
        format!("fn called() {{}}\n{open}{}\n", "}".repeat(count))
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_path_reads_in_linear_time() {
    assert_linear("a long path", |count| {
        let path = vec!["seg"; count].join("::");
        format!("fn caller() {{ crate::{path}(); use crate::{path}::*; }}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_methods_of_types_of_one_name_read_in_linear_time() {
    assert_linear("methods of one type name", |count| {
        let modules: String = (0..count)
            .map(|at| {
                format!("mod m{at} {{ pub struct Same; impl Same {{ pub fn new() {{}} }} }}\n")
            })
            .collect();
        let calls: String = (0..count)
            .map(|at| format!("    m{at}::Same::new();\n"))
            .collect();
        format!("{modules}fn caller() {{\n{calls}}}\n")
    });
}
