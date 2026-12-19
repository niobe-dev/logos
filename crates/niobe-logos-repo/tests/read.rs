// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Each refusal of the reader, and its words, on a scratch directory laid
//! out for it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use niobe_logos_core::RepoPath;
use niobe_logos_repo::{Refusal, Root};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-read-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(at.join("repo")).expect("a scratch directory is made");
        Self(at)
    }

    fn repo(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let at = self.repo().join(path);
        if let Some(parent) = at.parent() {
            fs::create_dir_all(parent).expect("a directory is made");
        }
        fs::write(at, bytes).expect("a file is written");
    }

    fn root(&self) -> Root {
        Root::open(&self.repo()).expect("the root opens")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn path(text: &str) -> RepoPath {
    RepoPath::new(text).expect("the test names a path")
}

fn refusal(root: &Root, at: &str, most: u64) -> (Refusal, String) {
    let error = root.read(&path(at), most).expect_err("the read is refused");
    (error.why().clone(), error.to_string())
}

#[test]
fn a_regular_file_under_directories_reads_whole() {
    let scratch = Scratch::new();
    scratch.write("src/deep/lib.rs", b"fn main() {}\n");
    let root = scratch.root();
    assert_eq!(
        root.read(&path("src/deep/lib.rs"), 1024).expect("it reads"),
        b"fn main() {}\n"
    );
    assert_eq!(
        root.read_text(&path("src/deep/lib.rs"), 1024)
            .expect("it reads"),
        "fn main() {}\n"
    );
}

#[test]
fn a_file_of_exactly_the_limit_reads() {
    let scratch = Scratch::new();
    scratch.write("four", b"1234");
    assert_eq!(
        scratch.root().read(&path("four"), 4).expect("it reads"),
        b"1234"
    );
}

#[test]
fn a_fifo_is_refused_without_waiting_on_it() {
    let scratch = Scratch::new();
    let status = Command::new("mkfifo")
        .arg(scratch.repo().join("pipe"))
        .status()
        .expect("mkfifo runs");
    assert!(status.success());
    let (why, said) = refusal(&scratch.root(), "pipe", 1024);
    assert_eq!(why, Refusal::NotRegular { kind: "a FIFO" });
    assert_eq!(said, "pipe: a FIFO, not a regular file");
}

#[test]
fn a_link_to_dev_zero_is_refused() {
    let scratch = Scratch::new();
    symlink("/dev/zero", scratch.repo().join("zero")).expect("a link is made");
    let (why, said) = refusal(&scratch.root(), "zero", 1024);
    assert_eq!(why, Refusal::Link { at: path("zero") });
    assert_eq!(
        said,
        "zero: `zero` is a symbolic link, which is not followed"
    );
}

#[test]
fn a_link_out_of_the_root_is_refused() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("outside"), b"secret").expect("a file outside is written");
    symlink("../outside", scratch.repo().join("inside")).expect("a link is made");
    let (why, _) = refusal(&scratch.root(), "inside", 1024);
    assert_eq!(why, Refusal::Link { at: path("inside") });
}

#[test]
fn a_directory_swapped_for_a_link_is_refused() {
    let scratch = Scratch::new();
    scratch.write("src/lib.rs", b"fn kept() {}");
    let root = scratch.root();
    assert!(root.read(&path("src/lib.rs"), 1024).is_ok());
    fs::create_dir_all(scratch.0.join("elsewhere")).expect("a directory outside is made");
    fs::write(scratch.0.join("elsewhere/lib.rs"), b"fn planted() {}").expect("written");
    fs::rename(scratch.repo().join("src"), scratch.0.join("moved")).expect("moved away");
    symlink(scratch.0.join("elsewhere"), scratch.repo().join("src")).expect("a link is made");
    let (why, said) = refusal(&root, "src/lib.rs", 1024);
    assert_eq!(why, Refusal::Link { at: path("src") });
    assert_eq!(
        said,
        "src/lib.rs: `src` is a symbolic link, which is not followed"
    );
}

#[test]
fn a_file_over_the_limit_is_refused_by_its_size() {
    let scratch = Scratch::new();
    scratch.write("big", &[b'x'; 5000]);
    let (why, said) = refusal(&scratch.root(), "big", 4096);
    assert_eq!(
        why,
        Refusal::TooLarge {
            size: 5000,
            most: 4096
        }
    );
    assert_eq!(said, "big: 5000 bytes, past the 4096 it may be read to");
}

#[test]
fn bytes_that_are_not_utf8_are_refused_as_text_saying_where() {
    let scratch = Scratch::new();
    scratch.write("latin1", b"caf\xe9");
    let root = scratch.root();
    let error = root
        .read_text(&path("latin1"), 1024)
        .expect_err("refused as text");
    assert_eq!(error.why(), &Refusal::NotUtf8 { at: 3 });
    assert_eq!(error.to_string(), "latin1: not UTF-8 at byte 3");
    assert_eq!(
        root.read(&path("latin1"), 1024).expect("read as bytes"),
        b"caf\xe9"
    );
}

#[test]
fn a_missing_file_is_refused_as_nothing_there() {
    let scratch = Scratch::new();
    let (why, said) = refusal(&scratch.root(), "src/gone.rs", 1024);
    assert_eq!(why, Refusal::Missing);
    assert_eq!(said, "src/gone.rs: nothing is there");
}

#[test]
fn a_path_through_a_file_is_refused_at_the_file() {
    let scratch = Scratch::new();
    scratch.write("plain", b"x");
    let (why, said) = refusal(&scratch.root(), "plain/below", 1024);
    assert_eq!(why, Refusal::NotDirectory { at: path("plain") });
    assert_eq!(said, "plain/below: `plain` is not a directory");
}

#[test]
fn a_directory_is_refused_as_no_regular_file() {
    let scratch = Scratch::new();
    scratch.write("src/lib.rs", b"x");
    let (why, said) = refusal(&scratch.root(), "src", 1024);
    assert_eq!(
        why,
        Refusal::NotRegular {
            kind: "a directory"
        }
    );
    assert_eq!(said, "src: a directory, not a regular file");
}

#[test]
fn the_root_itself_is_refused_as_no_file() {
    let scratch = Scratch::new();
    let error = scratch
        .root()
        .read(&RepoPath::root(), 1024)
        .expect_err("refused");
    assert_eq!(error.why(), &Refusal::Root);
}

#[test]
fn a_root_that_is_no_directory_does_not_open() {
    let scratch = Scratch::new();
    scratch.write("file", b"x");
    assert!(Root::open(&scratch.repo().join("file")).is_err());
    assert!(Root::open(Path::new("/nonexistent/logos/root")).is_err());
}
