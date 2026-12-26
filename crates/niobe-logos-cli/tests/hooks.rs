// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos hooks install` and `logos hooks remove` against the real `git`:
//! the hooks written chain to the one already there and keep its exit
//! status, a checkout returns before the index is brought up to date, a
//! `logos` removed leaves git working, and removing them puts back what was
//! there byte for byte.
//!
//! The `logos` a hook runs is a stand-in script found first on `PATH`, as
//! the installed binary would be, so that a test reads what the hook ran
//! and when, and no real index is written under the operator's cache.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use common::{Scratch, write_executable};

const HOOKS: [&str; 4] = ["post-checkout", "post-merge", "post-commit", "post-rewrite"];

/// A repository with one commit, and a directory for the stand-in `logos`.
fn repository() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("src/lib.rs", b"pub fn a() {}\n");
    scratch.commit_all();
    fs::create_dir_all(scratch.cache("bin")).expect("the scratch is writable");
    scratch
}

/// The stand-in `logos` the hooks are written to run: `body` after the
/// `#!/bin/sh` line.
fn stand_in(scratch: &Scratch, body: &str) -> PathBuf {
    let logos = scratch.cache("bin").join("logos");
    write_executable(&logos, &format!("#!/bin/sh\n{body}"));
    logos
}

/// `logos hooks <args>` in the repository, with the stand-in's directory
/// first on `PATH`.
fn hooks(scratch: &Scratch, args: &[&str]) -> Output {
    let path = format!("{}:/usr/bin:/bin", scratch.cache("bin").display());
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .arg("hooks")
        .args(args)
        .current_dir(scratch.repo())
        .env("PATH", path)
        .env("LOGOS_CACHE_DIR", scratch.cache("c"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("logos runs")
}

/// `git <args>` in the repository, away from the operator's configuration.
fn git(scratch: &Scratch, args: &[&str]) -> Output {
    Command::new("git")
        .args(args)
        .current_dir(scratch.repo())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "maintenance.auto")
        .env("GIT_CONFIG_VALUE_0", "false")
        .env("GIT_CONFIG_KEY_1", "gc.auto")
        .env("GIT_CONFIG_VALUE_1", "0")
        .output()
        .expect("git runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn hooks_dir(scratch: &Scratch) -> PathBuf {
    scratch.repo().join(".git/hooks")
}

/// Every file in `dir` with its bytes and mode, by name.
fn files(dir: &Path) -> Vec<(String, Vec<u8>, u32)> {
    let mut found: Vec<(String, Vec<u8>, u32)> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| entry.expect("an entry").path())
                .filter(|path| path.is_file())
                .map(|path| {
                    let mode = fs::metadata(&path)
                        .expect("it is there")
                        .permissions()
                        .mode();
                    let name = path
                        .file_name()
                        .expect("a name")
                        .to_string_lossy()
                        .into_owned();
                    (name, fs::read(&path).expect("it reads"), mode)
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

/// Waits up to `most` for `path` to exist, and says whether it came.
fn comes(path: &Path, most: Duration) -> bool {
    let until = Instant::now() + most;
    while Instant::now() < until {
        if path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    path.exists()
}

#[test]
fn install_writes_the_four_hooks_running_the_logos_on_path_and_says_so() {
    let scratch = repository();
    let logos = stand_in(&scratch, "exit 0\n");

    let output = hooks(&scratch, &["install"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    for hook in HOOKS {
        let path = hooks_dir(&scratch).join(hook);
        let script = fs::read_to_string(&path).expect("the hook is written");
        assert!(script.starts_with("#!/bin/sh\n"), "{script}");
        assert!(
            script.contains(&format!("'{}'", logos.display())),
            "{script}"
        );
        let mode = fs::metadata(&path)
            .expect("it is there")
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "{hook} is executable");
        assert!(said.contains(&format!("{hook}  written")), "{said}");
    }
}

#[test]
fn a_hook_already_there_keeps_running_first_with_its_exit_status() {
    let scratch = repository();
    let before = scratch.cache("before");
    let after = scratch.cache("after");
    write_executable(
        &hooks_dir(&scratch).join("post-checkout"),
        &format!("#!/bin/sh\necho \"$#\" > '{}'\nexit 3\n", before.display()),
    );
    stand_in(
        &scratch,
        &format!(
            "if [ -f '{before}' ]; then echo first > '{after}'; else echo not-first > '{after}'; fi\n",
            before = before.display(),
            after = after.display()
        ),
    );
    let alone = git(&scratch, &["checkout", "-q", "-b", "alone"]);
    fs::remove_file(&before).expect("the hook that was there ran alone");
    let output = hooks(&scratch, &["install"]);
    assert!(output.status.success(), "{}", text(&output.stderr));

    let checkout = git(&scratch, &["checkout", "-q", "-b", "other"]);

    // Git reports any failing post-checkout as 1, so the hook's own status
    // is read by running it as git would, and git's against the hook alone.
    assert!(!alone.status.success(), "the hook alone fails the checkout");
    assert_eq!(
        checkout.status.code(),
        alone.status.code(),
        "{}",
        text(&checkout.stderr)
    );
    assert_eq!(
        fs::read_to_string(&before).expect("the hook that was there ran"),
        "3\n",
        "it was handed git's three arguments"
    );
    let direct = Command::new(hooks_dir(&scratch).join("post-checkout"))
        .args(["0", "0", "1"])
        .current_dir(scratch.repo())
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("the hook runs");
    assert_eq!(
        direct.status.code(),
        Some(3),
        "the hook ends with the status of the one it ran"
    );
    assert!(comes(&after, Duration::from_secs(15)), "logos never ran");
    assert_eq!(fs::read_to_string(&after).expect("logos ran"), "first\n");
}

#[test]
fn remove_puts_back_the_hook_that_was_there_byte_for_byte() {
    let scratch = repository();
    stand_in(&scratch, "exit 0\n");
    let dir = hooks_dir(&scratch);
    write_executable(&dir.join("post-checkout"), "#!/bin/sh\n# mine\r\nexit 0\n");
    fs::set_permissions(dir.join("post-checkout"), fs::Permissions::from_mode(0o750))
        .expect("the hook is there");
    let original = files(&dir);

    let installed = hooks(&scratch, &["install"]);
    assert!(installed.status.success(), "{}", text(&installed.stderr));
    assert_ne!(files(&dir), original);
    let removed = hooks(&scratch, &["remove"]);

    assert!(removed.status.success(), "{}", text(&removed.stderr));
    assert_eq!(files(&dir), original);
    let said = text(&removed.stdout);
    assert!(
        said.contains("post-checkout  taken out, the hook that was there put back"),
        "{said}"
    );
    assert!(said.contains("post-merge  taken out"), "{said}");
}

#[test]
fn a_checkout_returns_before_the_index_is_brought_up_to_date() {
    let scratch = repository();
    let (released, ran) = (scratch.cache("released"), scratch.cache("ran"));
    // The stand-in waits to be released, which the test does only once the
    // checkout has returned: a checkout that waited on it would wait out
    // the stand-in's minute and come back with `ran` written. Held by a file
    // and not by the clock, since the first run of a hook just written can
    // stall for seconds where something inspects new executables.
    stand_in(
        &scratch,
        &format!(
            "n=0\nwhile [ ! -e '{}' ] && [ $n -lt 1200 ]; do sleep 0.05; n=$((n + 1)); done\necho \"$1\" > '{}'\n",
            released.display(),
            ran.display()
        ),
    );
    let output = hooks(&scratch, &["install"]);
    assert!(output.status.success(), "{}", text(&output.stderr));

    let checkout = git(&scratch, &["checkout", "-q", "-b", "other"]);

    assert!(checkout.status.success(), "{}", text(&checkout.stderr));
    assert!(!ran.exists(), "the checkout waited on logos");
    fs::write(&released, "").expect("the stand-in is released");
    assert!(comes(&ran, Duration::from_secs(20)), "logos never ran");
    assert_eq!(fs::read_to_string(&ran).expect("it ran"), "index\n");
}

#[test]
fn a_logos_removed_after_the_hooks_were_installed_leaves_git_working() {
    let scratch = repository();
    let logos = stand_in(&scratch, "exit 0\n");
    let output = hooks(&scratch, &["install"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    fs::remove_file(&logos).expect("the stand-in is removed");

    let checkout = git(&scratch, &["checkout", "-q", "-b", "other"]);
    scratch.write("src/b.rs", b"pub fn b() {}\n");
    let added = git(&scratch, &["add", "src/b.rs"]);
    let commit = git(
        &scratch,
        &[
            "-c",
            "user.name=A",
            "-c",
            "user.email=a@example.com",
            "commit",
            "-qm",
            "b",
        ],
    );

    assert!(checkout.status.success(), "{}", text(&checkout.stderr));
    assert!(added.status.success(), "{}", text(&added.stderr));
    assert!(commit.status.success(), "{}", text(&commit.stderr));
    assert!(
        text(&checkout.stderr).is_empty(),
        "{}",
        text(&checkout.stderr)
    );
}

#[test]
fn a_hook_kept_aside_already_is_never_overwritten() {
    let scratch = repository();
    stand_in(&scratch, "exit 0\n");
    let dir = hooks_dir(&scratch);
    write_executable(&dir.join("post-merge"), "#!/bin/sh\necho theirs\n");
    write_executable(
        &dir.join("post-merge.before-logos"),
        "#!/bin/sh\necho older\n",
    );
    let merge_before = (
        fs::read(dir.join("post-merge")).expect("it is there"),
        fs::read(dir.join("post-merge.before-logos")).expect("it is there"),
    );

    let output = hooks(&scratch, &["install"]);

    assert!(!output.status.success(), "{}", text(&output.stdout));
    let said = text(&output.stdout);
    assert!(
        said.contains("post-merge  not written: post-merge.before-logos is in the way"),
        "{said}"
    );
    assert_eq!(
        (
            fs::read(dir.join("post-merge")).expect("it is there"),
            fs::read(dir.join("post-merge.before-logos")).expect("it is there"),
        ),
        merge_before
    );
    for hook in ["post-checkout", "post-commit", "post-rewrite"] {
        assert!(dir.join(hook).is_file(), "{hook} is written");
    }
}

#[test]
fn installing_again_changes_nothing() {
    let scratch = repository();
    stand_in(&scratch, "exit 0\n");
    let first = hooks(&scratch, &["install"]);
    assert!(first.status.success(), "{}", text(&first.stderr));
    let after_first = files(&hooks_dir(&scratch));

    let again = hooks(&scratch, &["install"]);

    assert!(again.status.success(), "{}", text(&again.stderr));
    assert_eq!(files(&hooks_dir(&scratch)), after_first);
    assert!(
        text(&again.stdout).contains("post-checkout  already in place"),
        "{}",
        text(&again.stdout)
    );
}

#[test]
fn remove_leaves_a_hook_logos_did_not_write_as_it_is() {
    let scratch = repository();
    let dir = hooks_dir(&scratch);
    write_executable(&dir.join("post-commit"), "#!/bin/sh\nexit 0\n");
    let before = files(&dir);

    let output = hooks(&scratch, &["remove"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(files(&dir), before);
    assert!(
        text(&output.stdout).contains("post-commit  not written by logos, left as it is"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn hooks_go_where_core_hooks_path_points() {
    let scratch = repository();
    stand_in(&scratch, "exit 0\n");
    scratch.git(&["config", "core.hooksPath", "tools/hooks"]);
    let default_before = files(&hooks_dir(&scratch));

    let output = hooks(&scratch, &["install"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    for hook in HOOKS {
        assert!(
            scratch.repo().join("tools/hooks").join(hook).is_file(),
            "{hook} is written where core.hooksPath points"
        );
    }
    assert_eq!(files(&hooks_dir(&scratch)), default_before);
}

#[test]
fn hooks_with_nothing_after_it_says_what_it_needs() {
    let scratch = repository();

    let output = hooks(&scratch, &[]);

    assert!(!output.status.success());
    assert!(
        text(&output.stderr).contains("hooks needs install or remove"),
        "{}",
        text(&output.stderr)
    );
}
