// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Git's list of a repository's files, from the real `git` and from
//! stand-ins that fail, flood or hang.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod executable;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use executable::write_executable;
use niobe_logos_repo::{Change, Git, GitError, Limits, Unlistable};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-git-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(at.join("repo")).expect("a scratch directory is made");
        fs::create_dir_all(at.join("bin")).expect("a scratch directory is made");
        Self(at)
    }

    fn repo(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn bin(&self) -> PathBuf {
        self.0.join("bin")
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let at = self.repo().join(path);
        if let Some(parent) = at.parent() {
            fs::create_dir_all(parent).expect("a directory is made");
        }
        fs::write(at, bytes).expect("a file is written");
    }

    /// A stand-in `git` in `bin` running `body` under `/bin/sh`, run once
    /// first doing nothing: the first run of a script just written can stall
    /// for seconds where something inspects new executables, and a test
    /// that times the stand-in would time that.
    fn stand_in(&self, body: &str) -> Git {
        let at = self.bin().join("git");
        write_executable(
            &at,
            &format!("#!/bin/sh\n[ \"$1\" = {WARM} ] && exit 0\n{body}\n"),
        );
        let warmed = Command::new(&at)
            .arg(WARM)
            .status()
            .expect("the stand-in runs");
        assert!(warmed.success(), "the stand-in did nothing: {warmed:?}");
        Git::find(Some(self.bin().as_os_str())).expect("the stand-in is found")
    }

    /// Runs the real `git` in the repository, away from the operator's own
    /// configuration.
    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(self.repo())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            // A commit leaves `git maintenance run --auto` working in the
            // background, writing and removing files under `.git` after the
            // commit has returned, which a test of what Logos leaves there
            // would read as Logos's own.
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", "maintenance.auto")
            .env("GIT_CONFIG_VALUE_0", "false")
            .env("GIT_CONFIG_KEY_1", "gc.auto")
            .env("GIT_CONFIG_VALUE_1", "0")
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?} succeeds");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn real_git() -> Git {
    Git::find(std::env::var_os("PATH").as_deref()).expect("git is on this machine's PATH")
}

fn shown(git: &Git, root: &Path) -> Vec<String> {
    git.list(root, Limits::default())
        .expect("git lists the files")
        .paths()
        .iter()
        .map(|path| path.as_str().to_owned())
        .collect()
}

#[test]
fn the_files_listed_are_those_tracked_and_those_untracked_but_not_ignored() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write(".gitignore", b"*.log\ntarget/\n");
    scratch.write("src/lib.rs", b"pub fn a() {}\n");
    scratch.git(&["add", "src/lib.rs"]);
    scratch.write("src/new.rs", b"fn b() {}\n");
    scratch.write("run.log", b"noise\n");
    scratch.write("target/debug/out", b"built\n");

    assert_eq!(
        shown(&real_git(), &scratch.repo()),
        [".gitignore", "src/lib.rs", "src/new.rs"]
    );
}

#[test]
fn a_path_listed_twice_is_listed_once_and_the_list_is_sorted() {
    let scratch = Scratch::new();
    let git = scratch.stand_in(r"printf 'b.rs\0a.rs\0b.rs\0'");

    assert_eq!(shown(&git, &scratch.repo()), ["a.rs", "b.rs"]);
}

#[test]
fn a_name_that_is_not_utf8_or_holds_a_control_is_unlisted_and_shown_defused() {
    let scratch = Scratch::new();
    let git = scratch.stand_in(r"printf 'ok.rs\0bad\377.rs\0red\033[31m.rs\0'");

    let listing = git
        .list(&scratch.repo(), Limits::default())
        .expect("git lists the files");

    assert_eq!(listing.paths().len(), 1);
    let unlisted: Vec<(String, bool)> = listing
        .unlisted()
        .iter()
        .map(|name| {
            (
                name.shown().to_owned(),
                matches!(name.why(), Unlistable::NotUtf8),
            )
        })
        .collect();
    assert_eq!(
        unlisted,
        [
            (r"bad\x{ff}.rs".to_owned(), true),
            (r"red\u{1b}[31m.rs".to_owned(), false),
        ]
    );
}

#[test]
fn no_git_on_an_absolute_entry_of_path_is_said_as_not_found() {
    let scratch = Scratch::new();
    let mut path = OsString::from("relative/bin::");
    path.push(scratch.bin().as_os_str());

    let error = Git::find(Some(&path)).expect_err("no git is there");

    assert_eq!(error, GitError::NotFound);
    assert_eq!(
        error.to_string(),
        "git was not found on any absolute entry of PATH"
    );
    assert_eq!(Git::find(None).expect_err("no PATH"), GitError::NotFound);
}

#[test]
fn a_git_that_is_not_executable_is_passed_over() {
    let scratch = Scratch::new();
    fs::write(scratch.bin().join("git"), "#!/bin/sh\n").expect("a file is written");

    assert_eq!(
        Git::find(Some(scratch.bin().as_os_str())).expect_err("it is not executable"),
        GitError::NotFound
    );
}

#[test]
fn git_outside_a_repository_fails_naming_what_was_run_and_what_it_said() {
    let scratch = Scratch::new();

    let error = real_git()
        .list(&scratch.repo(), Limits::default())
        .expect_err("the directory is no repository");

    let GitError::Failed {
        command,
        code,
        said,
    } = &error
    else {
        panic!("a failure, not {error:?}");
    };
    assert!(
        command.ends_with(
            "git --no-optional-locks -c core.fsmonitor=false ls-files -z --cached --others --exclude-standard"
        ),
        "{command}"
    );
    assert_eq!(*code, Some(128));
    let direct = Command::new("git")
        .args(["ls-files"])
        .current_dir(scratch.repo())
        .output()
        .expect("git runs");
    let first = String::from_utf8_lossy(&direct.stderr);
    assert_eq!(said, first.lines().next().expect("git says why"));
}

#[test]
fn what_a_failing_git_says_is_its_first_line_shown_defused() {
    let scratch = Scratch::new();
    let git = scratch.stand_in("printf 'boom\\033[2J\\nsecond\\n' >&2\nexit 3");

    let error = git
        .list(&scratch.repo(), Limits::default())
        .expect_err("the stand-in fails");

    let shown = error.to_string();
    assert!(shown.ends_with(r"exited with 3: boom\u{1b}[2J"), "{shown}");
    assert!(!shown.contains('\u{1b}'), "{shown:?}");
}

#[test]
fn git_is_handed_only_the_absolute_entries_of_path() {
    let scratch = Scratch::new();
    let at = scratch.bin().join("git");
    write_executable(&at, "#!/bin/sh\nprintf '%s' \"$PATH\" >&2\nexit 1\n");
    let mut path = OsString::from("relative::");
    path.push(scratch.bin().as_os_str());
    path.push(":.");
    let git = Git::find(Some(&path)).expect("the stand-in is found");

    let error = git
        .list(&scratch.repo(), Limits::default())
        .expect_err("the stand-in fails");

    let GitError::Failed { said, .. } = error else {
        panic!("a failure");
    };
    assert_eq!(said, scratch.bin().to_string_lossy());
}

#[test]
fn a_git_that_writes_past_the_limit_is_ended() {
    let scratch = Scratch::new();
    let git = scratch.stand_in(r"while :; do printf 'a.rs\0'; done");
    let limits = Limits {
        output: 1024,
        deadline: Duration::from_secs(20),
    };

    let error = git
        .list(&scratch.repo(), limits)
        .expect_err("the stand-in floods");

    assert!(
        matches!(error, GitError::TooMuch { most: 1024, .. }),
        "{error:?}"
    );
}

/// Whether the process `pid` the stand-in wrote to `ran` has gone, looked
/// at for up to two seconds while it is reaped.
fn ended(ran: &Path) -> bool {
    let pid = fs::read_to_string(ran).expect("the stand-in ran and wrote its child's pid");
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(2) {
        let alive = Command::new("kill")
            .args(["-0", pid.trim()])
            .status()
            .expect("kill runs")
            .success();
        if !alive {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// A deadline with room for a loaded machine to start the stand-in, which
/// has run once already (see `Scratch::stand_in`).
const DEADLINE: Duration = Duration::from_secs(6);

/// The argument a stand-in's first run, which only warms it, is handed.
const WARM: &str = "--warm-the-stand-in";

#[test]
fn a_git_that_never_ends_is_ended_at_the_deadline_with_what_it_started() {
    let scratch = Scratch::new();
    let git = scratch.stand_in("/bin/sleep 30 &\necho $! > \"${0%/*}/ran\"\nwait");
    let limits = Limits {
        output: 1024,
        deadline: DEADLINE,
    };
    let started = Instant::now();

    let error = git
        .list(&scratch.repo(), limits)
        .expect_err("the stand-in hangs");

    assert!(matches!(error, GitError::TimedOut { .. }), "{error:?}");
    assert!(started.elapsed() < DEADLINE + Duration::from_secs(5));
    assert!(
        ended(&scratch.bin().join("ran")),
        "the sleep it started is ended"
    );
}

#[test]
fn a_git_that_ends_leaving_its_output_held_open_is_answered_as_it_ends() {
    let scratch = Scratch::new();
    let git = scratch.stand_in("/bin/sleep 30 &\necho $! > \"${0%/*}/ran\"\nprintf 'a.rs\\0'");
    let limits = Limits {
        output: 1024,
        deadline: DEADLINE,
    };
    let started = Instant::now();

    let listed = git
        .list(&scratch.repo(), limits)
        .expect("the sleep holding its output is ended with it, so the listing ends");

    assert_eq!(listed.paths().len(), 1);
    assert!(
        started.elapsed() < DEADLINE,
        "answered without waiting for the deadline: {:?}",
        started.elapsed()
    );
    assert!(
        ended(&scratch.bin().join("ran")),
        "the sleep holding it is ended"
    );
}

#[test]
fn a_git_that_succeeds_leaves_nothing_it_started_running() {
    let scratch = Scratch::new();
    let git = scratch
        .stand_in("/bin/sleep 30 >/dev/null 2>&1 &\necho $! > \"${0%/*}/ran\"\nprintf 'a.rs\\0'");

    let listed = git
        .list(&scratch.repo(), Limits::default())
        .expect("the stand-in lists a file and ends");

    assert_eq!(listed.paths().len(), 1);
    assert!(
        ended(&scratch.bin().join("ran")),
        "the sleep it left behind is ended with it"
    );
}

#[test]
fn a_repository_with_no_commit_has_no_head() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);

    assert_eq!(
        real_git()
            .head(&scratch.repo(), Limits::default())
            .expect("git answers"),
        None
    );
}

#[test]
fn the_head_is_the_commit_checked_out() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("a.rs", b"fn a() {}\n");
    scratch.git(&["add", "a.rs"]);
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        "a",
    ]);
    let direct = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(scratch.repo())
        .output()
        .expect("git runs");

    let head = real_git()
        .head(&scratch.repo(), Limits::default())
        .expect("git answers")
        .expect("there is a commit");

    assert_eq!(
        head.as_str(),
        String::from_utf8_lossy(&direct.stdout).trim()
    );
}

#[test]
fn a_head_that_is_no_commit_name_is_refused_naming_what_was_run() {
    let scratch = Scratch::new();
    let git = scratch.stand_in("printf 'not a name\\n'");

    let error = git
        .head(&scratch.repo(), Limits::default())
        .expect_err("the answer is no commit's name");

    assert!(matches!(error, GitError::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("rev-parse"), "{error}");
}

/// A repository with one file of each standing against its commit.
fn standing(scratch: &Scratch) {
    scratch.git(&["init", "-q"]);
    scratch.write(".gitignore", b"*.log\n");
    scratch.write("same.rs", b"fn same() {}\n");
    scratch.write("edited.rs", b"fn edited() {}\n");
    scratch.write("dir/staged.rs", b"fn staged() {}\n");
    scratch.git(&["add", ".gitignore", "same.rs", "edited.rs"]);
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        "a",
    ]);
    scratch.write("edited.rs", b"fn edited() { 1 }\n");
    scratch.git(&["add", "dir/staged.rs"]);
    scratch.write("dir/new.rs", b"fn new() {}\n");
    scratch.write("noise.log", b"noise\n");
}

#[test]
fn the_files_changed_against_the_head_are_the_edited_the_staged_and_the_untracked() {
    let scratch = Scratch::new();
    standing(&scratch);

    let changed: Vec<String> = real_git()
        .changed(&scratch.repo(), Limits::default())
        .expect("git answers")
        .iter()
        .map(|path| path.as_str().to_owned())
        .collect();

    assert_eq!(changed, ["dir/new.rs", "dir/staged.rs", "edited.rs"]);
}

#[test]
fn asking_what_changed_writes_nothing_in_the_repository() {
    let scratch = Scratch::new();
    standing(&scratch);
    let index = scratch.repo().join(".git/index");
    std::thread::sleep(Duration::from_millis(1100));
    scratch.write("same.rs", b"fn same() {}\n");
    let before = fs::read(&index).expect("the index is there");
    let entries = |dir: &Path| {
        let mut names: Vec<_> = fs::read_dir(dir)
            .expect("the directory lists")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        names.sort();
        names
    };
    let listed = entries(&scratch.repo().join(".git"));

    real_git()
        .changed(&scratch.repo(), Limits::default())
        .expect("git answers");

    assert_eq!(fs::read(&index).expect("the index is there"), before);
    assert_eq!(entries(&scratch.repo().join(".git")), listed);
}

#[test]
fn the_top_of_a_work_tree_is_found_from_a_directory_inside_it() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("deep/er/a.rs", b"fn a() {}\n");

    let top = real_git()
        .toplevel(&scratch.repo().join("deep/er"), Limits::default())
        .expect("git answers");

    assert_eq!(
        fs::canonicalize(top).expect("the top is there"),
        fs::canonicalize(scratch.repo()).expect("the repository is there")
    );
}

#[test]
fn the_hooks_directory_is_the_one_in_the_git_directory_by_default() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("deep/a.rs", b"fn a() {}\n");

    let hooks = real_git()
        .hooks(&scratch.repo(), Limits::default())
        .expect("git answers");

    assert!(hooks.is_absolute(), "{}", hooks.display());
    assert_eq!(hooks, scratch.repo().join(".git/hooks"));
}

#[test]
fn the_hooks_directory_is_where_core_hooks_path_points() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.git(&["config", "core.hooksPath", "tools/hooks"]);

    let hooks = real_git()
        .hooks(&scratch.repo(), Limits::default())
        .expect("git answers");

    assert_eq!(hooks, scratch.repo().join("tools/hooks"));
}

#[test]
fn outside_a_work_tree_there_is_no_top_and_git_says_why() {
    let scratch = Scratch::new();

    let error = real_git()
        .toplevel(&scratch.repo(), Limits::default())
        .expect_err("no repository is there");

    assert!(
        matches!(
            error,
            GitError::Failed {
                code: Some(128),
                ..
            }
        ),
        "{error:?}"
    );
}

fn commit_all(scratch: &Scratch) {
    scratch.git(&["add", "-A"]);
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        "a",
    ]);
}

#[test]
fn each_change_says_whether_the_file_was_edited_is_untracked_or_was_removed() {
    let scratch = Scratch::new();
    standing(&scratch);
    fs::remove_file(scratch.repo().join("same.rs")).expect("removed");

    let changes: Vec<(String, Change)> = real_git()
        .changes(&scratch.repo(), Limits::default())
        .expect("git answers")
        .into_iter()
        .map(|(path, change)| (path.as_str().to_owned(), change))
        .collect();

    assert_eq!(
        changes,
        [
            ("dir/new.rs".to_owned(), Change::Untracked),
            ("dir/staged.rs".to_owned(), Change::Edited),
            ("edited.rs".to_owned(), Change::Edited),
            ("same.rs".to_owned(), Change::Removed),
        ]
    );
}

#[test]
fn the_lines_changed_are_read_off_the_diff_against_the_head() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    let lines: Vec<String> = (1..=10).map(|at| format!("line {at}")).collect();
    scratch.write("a.txt", format!("{}\n", lines.join("\n")).as_bytes());
    commit_all(&scratch);
    let mut now = lines.clone();
    now[2] = "changed 3".to_owned();
    now[6] = "changed 7".to_owned();
    now[7] = "changed 8".to_owned();
    now.truncate(9);
    scratch.write("a.txt", format!("{}\n", now.join("\n")).as_bytes());

    let changed = real_git()
        .changed_lines(&scratch.repo(), &path("a.txt"), Limits::default())
        .expect("git answers");

    assert_eq!(changed, [(3, 3), (7, 8), (9, 9)]);
}

#[test]
fn the_lines_changed_are_read_with_no_program_the_repository_names_and_by_the_literal_path() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    let mark = scratch.0.join("ran");
    let external = scratch.bin().join("external");
    write_executable(
        &external,
        &format!("#!/bin/sh\ntouch '{}'\n", mark.display()),
    );
    scratch.write("a*.txt", b"one\ntwo\n");
    scratch.write("ab.txt", b"one\ntwo\n");
    scratch.write(".gitattributes", b"*.txt diff=shown\n");
    commit_all(&scratch);
    scratch.git(&["config", "diff.external", &external.display().to_string()]);
    scratch.git(&[
        "config",
        "diff.shown.command",
        &external.display().to_string(),
    ]);
    scratch.git(&[
        "config",
        "diff.shown.textconv",
        &external.display().to_string(),
    ]);
    scratch.write("a*.txt", b"one\nTWO\n");
    scratch.write("ab.txt", b"ONE\ntwo\n");

    let changed = real_git()
        .changed_lines(&scratch.repo(), &path("a*.txt"), Limits::default())
        .expect("git answers");

    assert_eq!(changed, [(2, 2)]);
    assert!(!mark.exists(), "no program the repository names was run");
}

fn path(text: &str) -> niobe_logos_core::RepoPath {
    niobe_logos_core::RepoPath::new(text).expect("the test names a path")
}

#[test]
fn the_remotes_are_read_by_name_and_url_and_none_is_no_remote() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    assert_eq!(
        real_git()
            .remotes(&scratch.repo(), Limits::default())
            .expect("git answers"),
        Vec::<(String, String)>::new()
    );
    scratch.git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:someone/thing.git",
    ]);
    scratch.git(&["remote", "add", "mirror.two", "/srv/git/thing"]);
    assert_eq!(
        real_git()
            .remotes(&scratch.repo(), Limits::default())
            .expect("git answers"),
        [
            (
                "origin".to_owned(),
                "git@github.com:someone/thing.git".to_owned()
            ),
            ("mirror.two".to_owned(), "/srv/git/thing".to_owned()),
        ]
    );
}

/// Commits what is staged in `scratch` with the message `message`, and
/// says the commit's full name.
fn committed(scratch: &Scratch, message: &str) -> String {
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        message,
    ]);
    let named = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(scratch.repo())
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&named.stdout).trim().to_owned()
}

#[test]
fn each_file_under_a_directory_is_dated_by_the_first_commit_that_added_it() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("kept/one.md", b"one\n");
    scratch.write("elsewhere.md", b"not under it\n");
    scratch.git(&["add", "."]);
    let first = committed(&scratch, "first");
    scratch.write("kept/two.md", b"two\n");
    scratch.git(&["add", "."]);
    let second = committed(&scratch, "second");
    scratch.git(&["rm", "-q", "kept/one.md"]);
    let _ = committed(&scratch, "gone");
    scratch.write("kept/one.md", b"one\n");
    scratch.git(&["add", "."]);
    let _ = committed(&scratch, "back");
    scratch.write("kept/three.md", b"never committed\n");

    let added = real_git()
        .added(&scratch.repo(), &path("kept"), Limits::default())
        .expect("git answers");

    let shown: Vec<(&str, &str)> = added
        .iter()
        .map(|(path, brought)| (path.as_str(), brought.commit.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("kept/one.md", first.as_str()),
            ("kept/two.md", second.as_str())
        ]
    );
}

#[test]
fn dating_what_was_added_runs_no_signature_program_the_repository_names() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("kept/one.md", b"one\n");
    scratch.git(&["add", "."]);
    let first = committed(&scratch, "first");
    let mark = scratch.0.join("ran");
    let program = scratch.bin().join("sign");
    write_executable(
        &program,
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", mark.display()),
    );
    let shown = program.display().to_string();
    scratch.git(&["config", "log.showSignature", "true"]);
    scratch.git(&["config", "gpg.program", &shown]);

    let added = real_git()
        .added(&scratch.repo(), &path("kept"), Limits::default())
        .expect("git answers");

    assert_eq!(
        added
            .get(&path("kept/one.md"))
            .map(|brought| brought.commit.as_str()),
        Some(first.as_str())
    );
    assert!(!mark.exists(), "no program the repository names was run");
}

#[test]
fn each_file_added_carries_the_email_its_commit_was_authored_under() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("kept/mine.md", b"mine\n");
    scratch.git(&["add", "."]);
    let _ = committed(&scratch, "mine");
    scratch.write("kept/theirs.md", b"theirs\n");
    scratch.git(&["add", "."]);
    scratch.git(&[
        "-c",
        "user.name=B",
        "-c",
        "user.email=b@example.com",
        "commit",
        "-qm",
        "theirs",
    ]);

    let added = real_git()
        .added(&scratch.repo(), &path("kept"), Limits::default())
        .expect("git answers");

    let authors: Vec<(&str, &str)> = added
        .iter()
        .map(|(path, brought)| (path.as_str(), brought.author.as_str()))
        .collect();
    assert_eq!(
        authors,
        [
            ("kept/mine.md", "a@example.com"),
            ("kept/theirs.md", "b@example.com")
        ]
    );
}

#[test]
fn a_file_named_as_a_commit_is_not_read_as_one() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("kept/one.md", b"one\n");
    scratch.git(&["add", "."]);
    let first = committed(&scratch, "first");
    let forged = format!("commit {}", "0".repeat(40));
    scratch.write(&format!("kept/{forged}"), b"forged\n");
    scratch.write("kept/two.md", b"two\n");
    scratch.git(&["add", "."]);
    let second = committed(&scratch, "second");

    let added = real_git()
        .added(&scratch.repo(), &path("kept"), Limits::default())
        .expect("git answers");

    let shown: Vec<(&str, &str)> = added
        .iter()
        .map(|(path, brought)| (path.as_str(), brought.commit.as_str()))
        .collect();
    let forged_path = format!("kept/{forged}");
    assert_eq!(
        shown,
        [
            (forged_path.as_str(), second.as_str()),
            ("kept/one.md", first.as_str()),
            ("kept/two.md", second.as_str())
        ]
    );
}

#[test]
fn the_author_is_the_email_the_repository_configures_for_its_commits() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.git(&["config", "user.name", "Me"]);
    scratch.git(&["config", "user.email", "me@example.com"]);

    let author = real_git()
        .author(&scratch.repo(), Limits::default())
        .expect("git answers");

    assert_eq!(author.as_deref(), Some("me@example.com"));
}

#[test]
fn a_file_is_in_the_index_once_staged_whether_or_not_it_was_committed() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("kept/[a].md", b"one\n");
    scratch.write("kept/a.md", b"two\n");
    scratch.git(&["add", "kept/a.md"]);
    let staged = |at: &str| {
        real_git()
            .in_index(&scratch.repo(), &path(at), Limits::default())
            .expect("git answers")
    };

    assert!(staged("kept/a.md"));
    assert!(!staged("kept/[a].md"), "a path is no pattern");
    committed(&scratch, "one");
    assert!(staged("kept/a.md"));
    scratch.git(&["rm", "-q", "--cached", "kept/a.md"]);
    assert!(!staged("kept/a.md"));
}
