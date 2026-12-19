// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The package and module a Rust file is read as, from where it lies.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::place;

fn placed(path: &str) -> (String, Vec<String>) {
    let place = place(&RepoPath::new(path).expect("a path"), "repo");
    (place.package().to_owned(), place.module().to_vec())
}

fn expect(path: &str, package: &str, module: &[&str]) {
    assert_eq!(
        placed(path),
        (
            package.to_owned(),
            module.iter().map(|part| (*part).to_owned()).collect()
        ),
        "{path}"
    );
}

#[test]
fn a_crates_root_file_is_its_packages_root_module() {
    expect("crates/a-b/src/lib.rs", "a-b", &[]);
    expect("crates/a-b/src/main.rs", "a-b", &[]);
}

#[test]
fn a_file_under_src_is_the_module_its_path_names() {
    expect("crates/a/src/read.rs", "a", &["read"]);
    expect("crates/a/src/read/uses.rs", "a", &["read", "uses"]);
    expect("crates/a/src/read/mod.rs", "a", &["read"]);
    expect("crates/a/src/read/lib.rs", "a", &["read", "lib"]);
}

#[test]
fn a_package_at_the_repositorys_root_is_named_as_the_caller_says() {
    expect("src/lib.rs", "repo", &[]);
    expect("src/read.rs", "repo", &["read"]);
    expect("build.rs", "repo", &[]);
}

#[test]
fn a_test_a_bench_an_example_and_a_binary_are_each_a_root() {
    expect("crates/a/tests/cli.rs", "a", &[]);
    expect("crates/a/tests/big/main.rs", "a", &[]);
    expect("crates/a/benches/speed.rs", "a", &[]);
    expect("crates/a/examples/show.rs", "a", &[]);
    expect("crates/a/src/bin/tool.rs", "a", &[]);
    expect("crates/a/src/bin/tool/main.rs", "a", &[]);
}

#[test]
fn a_module_shared_by_tests_is_named_from_the_tests_directory() {
    expect("crates/a/tests/common/mod.rs", "a", &["common"]);
}

#[test]
fn a_build_script_is_its_packages_root() {
    expect("crates/a/build.rs", "a", &[]);
    expect("xtask/src/main.rs", "xtask", &[]);
}
