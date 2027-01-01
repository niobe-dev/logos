// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A file added and a directory listed by the directories on the way, on a
//! scratch directory laid out for each: added once and never written over,
//! never through a link, and never leaving half a file behind.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use niobe_logos_core::RepoPath;
use niobe_logos_repo::{Access, Added, Removed, Replaced, Root, Unwritable};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-add-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(at.join("repo")).expect("a scratch directory is made");
        fs::create_dir_all(at.join("outside")).expect("a scratch directory is made");
        Self(at)
    }

    fn repo(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn outside(&self) -> PathBuf {
        self.0.join("outside")
    }

    fn root(&self) -> Root {
        Root::open(&self.repo()).expect("the root opens")
    }

    /// Every name under `dir` of the repository, hidden ones included.
    fn names(&self, dir: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.repo().join(dir))
            .expect("the directory lists")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .into_string()
                    .expect("a UTF-8 name")
            })
            .collect();
        names.sort();
        names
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

fn refusal(error: &niobe_logos_repo::WriteError) -> &Unwritable {
    error.why()
}

#[test]
fn a_file_added_holds_its_bytes_in_the_directories_made_for_it() {
    let scratch = Scratch::new();
    let added = scratch
        .root()
        .add(&path(".logos/records/a.md"), b"one", Access::Shared)
        .expect("added");
    assert_eq!(added, Added::Written);
    assert_eq!(
        fs::read(scratch.repo().join(".logos/records/a.md")).expect("read"),
        b"one"
    );
    assert_eq!(
        scratch.names(".logos/records"),
        ["a.md"],
        "nothing staged is left"
    );
}

#[test]
fn a_name_added_again_keeps_the_file_already_there() {
    let scratch = Scratch::new();
    let root = scratch.root();
    root.add(&path("r/a.md"), b"first", Access::Shared)
        .expect("added");
    let again = root
        .add(&path("r/a.md"), b"second", Access::Shared)
        .expect("added again");
    assert_eq!(again, Added::AlreadyThere);
    assert_eq!(
        fs::read(scratch.repo().join("r/a.md")).expect("read"),
        b"first"
    );
    assert_eq!(scratch.names("r"), ["a.md"], "nothing staged is left");
}

#[test]
fn a_link_on_the_way_is_refused_and_nothing_is_written_through_it() {
    let scratch = Scratch::new();
    symlink(scratch.outside(), scratch.repo().join(".logos")).expect("a link is made");
    let error = scratch
        .root()
        .add(&path(".logos/records/a.md"), b"one", Access::Shared)
        .expect_err("refused");
    assert_eq!(refusal(&error), &Unwritable::Link { at: path(".logos") });
    assert_eq!(
        fs::read_dir(scratch.outside()).expect("lists").count(),
        0,
        "nothing reached the directory the link leads to"
    );
}

#[test]
fn a_link_under_the_name_is_refused_and_not_followed() {
    let scratch = Scratch::new();
    fs::create_dir_all(scratch.repo().join("r")).expect("a directory");
    let target = scratch.outside().join("target");
    symlink(&target, scratch.repo().join("r/a.md")).expect("a link is made");
    let error = scratch
        .root()
        .add(&path("r/a.md"), b"one", Access::Shared)
        .expect_err("refused");
    assert_eq!(refusal(&error), &Unwritable::Occupied);
    assert!(!target.exists(), "the link was not written through");
}

#[test]
fn a_file_where_a_directory_belongs_is_refused() {
    let scratch = Scratch::new();
    fs::write(scratch.repo().join(".logos"), b"").expect("a file");
    let error = scratch
        .root()
        .add(&path(".logos/records/a.md"), b"one", Access::Shared)
        .expect_err("refused");
    assert_eq!(
        refusal(&error),
        &Unwritable::NotDirectory { at: path(".logos") }
    );
}

#[test]
fn the_root_is_no_file_to_add() {
    let scratch = Scratch::new();
    let error = scratch
        .root()
        .add(&RepoPath::root(), b"one", Access::Shared)
        .expect_err("refused");
    assert_eq!(refusal(&error), &Unwritable::Root);
}

#[test]
fn what_its_owner_alone_may_read_is_made_so() {
    let scratch = Scratch::new();
    scratch
        .root()
        .add(&path("private/records/a.md"), b"one", Access::Owner)
        .expect("added");
    let mode = |at: &str| {
        fs::metadata(scratch.repo().join(at))
            .expect("there")
            .permissions()
            .mode()
            & 0o777
    };
    assert_eq!(mode("private"), 0o700);
    assert_eq!(mode("private/records"), 0o700);
    assert_eq!(mode("private/records/a.md"), 0o600);
}

#[test]
fn many_adding_one_name_at_once_leave_one_whole_file() {
    let scratch = Scratch::new();
    let bytes: Vec<u8> = (0..64 * 1024).map(|at| (at % 251) as u8).collect();
    for round in 0..20 {
        let name = path(&format!("r/{round}.md"));
        let start = Arc::new(Barrier::new(8));
        let added: Vec<Added> = std::thread::scope(|scope| {
            let writers: Vec<_> = (0..8)
                .map(|_| {
                    let start = Arc::clone(&start);
                    let root = scratch.root();
                    let (name, bytes) = (&name, &bytes);
                    scope.spawn(move || {
                        start.wait();
                        root.add(name, bytes, Access::Shared).expect("added")
                    })
                })
                .collect();
            writers
                .into_iter()
                .map(|writer| writer.join().expect("a writer ends"))
                .collect()
        });
        let written = added.iter().filter(|one| **one == Added::Written).count();
        assert_eq!(written, 1, "round {round}: {added:?}");
        assert_eq!(
            fs::read(scratch.repo().join(name.as_str())).expect("read"),
            bytes,
            "round {round}"
        );
    }
    let names = scratch.names("r");
    assert_eq!(names.len(), 20, "nothing staged is left: {names:?}");
}

#[test]
fn a_listing_names_the_regular_files_and_the_directories_and_counts_the_rest() {
    let scratch = Scratch::new();
    let records = scratch.repo().join("r");
    fs::create_dir_all(records.join("sub")).expect("a directory");
    fs::write(records.join("b.md"), b"").expect("a file");
    fs::write(records.join("a.md"), b"").expect("a file");
    symlink(scratch.outside(), records.join("link.md")).expect("a link");
    symlink(records.join("sub"), records.join("linked")).expect("a link");
    let listed = scratch.root().list(&path("r"), 100).expect("listed");
    assert_eq!(listed.names(), ["a.md", "b.md"]);
    assert_eq!(listed.folders(), ["sub"], "a link to a directory is none");
    assert_eq!(listed.others(), 2);
}

#[test]
fn a_listing_refuses_a_missing_directory_a_link_and_too_many_entries() {
    let scratch = Scratch::new();
    let root = scratch.root();
    assert_eq!(
        refusal(&root.list(&path("r"), 100).expect_err("refused")),
        &Unwritable::Missing { at: path("r") }
    );
    symlink(scratch.outside(), scratch.repo().join("r")).expect("a link");
    fs::write(scratch.outside().join("a.md"), b"").expect("a file");
    assert_eq!(
        refusal(&root.list(&path("r"), 100).expect_err("refused")),
        &Unwritable::Link { at: path("r") }
    );
    fs::create_dir_all(scratch.repo().join("many")).expect("a directory");
    for at in 0..5 {
        fs::write(scratch.repo().join(format!("many/{at}.md")), b"").expect("a file");
    }
    assert_eq!(
        refusal(&root.list(&path("many"), 4).expect_err("refused")),
        &Unwritable::TooMany { most: 4 }
    );
    assert_eq!(
        root.list(&path("many"), 5).expect("listed").names().len(),
        5
    );
}

#[test]
fn a_listing_of_the_first_keeps_the_first_names_by_name_and_counts_every_entry_past_them() {
    let scratch = Scratch::new();
    let many = scratch.repo().join("many");
    fs::create_dir_all(many.join("sub")).expect("a directory");
    for name in ["e.md", "b.md", "d.md", "a.md", "c.md"] {
        fs::write(many.join(name), b"").expect("a file");
    }
    symlink(scratch.outside(), many.join("link.md")).expect("a link");

    let listed = scratch.root().list_first(&path("many"), 3).expect("listed");

    assert_eq!(listed.names(), ["a.md", "b.md", "c.md"]);
    assert_eq!(listed.past(), 2, "d.md and e.md");
    assert_eq!(listed.folders(), ["sub"]);
    assert_eq!(listed.others(), 1);
    let all = scratch.root().list_first(&path("many"), 5).expect("listed");
    assert_eq!(all.names().len(), 5);
    assert_eq!(all.past(), 0);
    assert_eq!(
        scratch
            .root()
            .list(&path("many"), 100)
            .expect("listed")
            .past(),
        0,
        "a listing refused past its most leaves nothing past it"
    );
}

#[test]
fn a_listing_of_the_first_refuses_a_link_as_a_listing_does() {
    let scratch = Scratch::new();
    symlink(scratch.outside(), scratch.repo().join("r")).expect("a link");
    assert_eq!(
        refusal(
            &scratch
                .root()
                .list_first(&path("r"), 100)
                .expect_err("refused")
        ),
        &Unwritable::Link { at: path("r") }
    );
}

#[test]
fn a_file_replaced_holds_the_new_bytes_where_it_still_held_the_old() {
    let scratch = Scratch::new();
    fs::write(scratch.repo().join("a.json"), b"old").expect("written");
    let replaced = scratch
        .root()
        .replace(&path("a.json"), b"old", b"new")
        .expect("replaced");
    assert_eq!(replaced, Replaced::Written);
    assert_eq!(
        fs::read(scratch.repo().join("a.json")).expect("read"),
        b"new"
    );
    assert_eq!(scratch.names("."), ["a.json"], "nothing staged is left");
}

#[test]
fn a_file_replaced_keeps_who_may_read_it() {
    use std::os::unix::fs::PermissionsExt;
    for mode in [0o600, 0o644, 0o664] {
        let scratch = Scratch::new();
        let file = scratch.repo().join("a.json");
        fs::write(&file, b"old").expect("written");
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).expect("set");
        scratch
            .root()
            .replace(&path("a.json"), b"old", b"new")
            .expect("replaced");
        let now = fs::metadata(&file).expect("there").permissions().mode();
        assert_eq!(now & 0o7777, mode, "{now:o}");
    }
}

#[test]
fn a_file_that_changed_since_it_was_read_is_left_as_it_is() {
    let scratch = Scratch::new();
    fs::write(scratch.repo().join("a.json"), b"changed").expect("written");
    let replaced = scratch
        .root()
        .replace(&path("a.json"), b"old", b"new")
        .expect("asked");
    assert_eq!(replaced, Replaced::Changed);
    assert_eq!(
        fs::read(scratch.repo().join("a.json")).expect("read"),
        b"changed"
    );
}

#[test]
fn a_link_or_nothing_under_the_name_is_not_replaced() {
    let scratch = Scratch::new();
    let target = scratch.outside().join("target.json");
    fs::write(&target, b"old").expect("written");
    symlink(&target, scratch.repo().join("a.json")).expect("a link is planted");
    let linked = scratch
        .root()
        .replace(&path("a.json"), b"old", b"new")
        .expect_err("a link is refused");
    let missing = scratch
        .root()
        .replace(&path("b.json"), b"", b"new")
        .expect_err("nothing is there");
    assert!(
        matches!(refusal(&linked), Unwritable::Unread(_)),
        "{linked}"
    );
    assert!(
        matches!(refusal(&missing), Unwritable::Unread(_)),
        "{missing}"
    );
    assert_eq!(fs::read(&target).expect("read"), b"old");
    assert!(!scratch.repo().join("b.json").exists());
}

#[test]
fn a_file_is_removed_only_where_it_still_holds_what_it_was_read_as() {
    let scratch = Scratch::new();
    fs::write(scratch.repo().join("a.md"), b"now").expect("written");
    let changed = scratch
        .root()
        .remove(&path("a.md"), b"before")
        .expect("asked");
    assert_eq!(changed, Removed::Changed);
    assert_eq!(scratch.names("."), ["a.md"]);

    let removed = scratch.root().remove(&path("a.md"), b"now").expect("asked");
    assert_eq!(removed, Removed::Removed);
    assert!(scratch.names(".").is_empty());
}

#[test]
fn a_link_under_the_name_or_on_the_way_is_not_removed() {
    let scratch = Scratch::new();
    let target = scratch.outside().join("a.md");
    fs::write(&target, b"theirs").expect("written");
    symlink(&target, scratch.repo().join("a.md")).expect("a link is planted");
    symlink(scratch.outside(), scratch.repo().join("dir")).expect("a link is planted");

    for named in ["a.md", "dir/a.md", "none.md"] {
        let refused = scratch
            .root()
            .remove(&path(named), b"theirs")
            .expect_err("refused");
        assert!(
            matches!(refusal(&refused), Unwritable::Unread(_)),
            "{refused}"
        );
    }
    assert_eq!(fs::read(&target).expect("read"), b"theirs");
    assert!(scratch.repo().join("a.md").symlink_metadata().is_ok());
}
