// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The files of a folder in no git repository, held to what the real `git`
//! lists once the same folder is made a repository.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use niobe_logos_repo::{FolderError, Git, GitError, Limits, files_under};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-folder-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&at).expect("a scratch directory is made");
        Self(at)
    }

    fn holding(paths: &[&str]) -> Self {
        let scratch = Self::new();
        for path in paths {
            scratch.write(path, b"x\n");
        }
        scratch
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let at = self.0.join(path);
        fs::create_dir_all(at.parent().expect("a parent")).expect("a directory is made");
        fs::write(at, bytes).expect("a file is written");
    }

    /// Makes the folder a repository, matching names by case as the walk
    /// does whatever the disk under it.
    fn git_init(&self) {
        for args in [&["init", "-q"][..], &["config", "core.ignorecase", "false"]] {
            let status = Command::new("git")
                .args(args)
                .current_dir(&self.0)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .status()
                .expect("git runs");
            assert!(status.success(), "git {args:?} succeeds");
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn walked(root: &Path) -> Vec<String> {
    files_under(root, Limits::default())
        .expect("the folder is walked")
        .files
        .iter()
        .map(|path| path.as_str().to_owned())
        .collect()
}

/// The files git lists in `root` with the operator's own ignore file unread.
fn listed_by_git(root: &Path) -> Vec<String> {
    let output = Command::new("git")
        .args(["ls-files", "-z", "--others", "--exclude-standard"])
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("XDG_CONFIG_HOME", "/nowhere")
        .output()
        .expect("git runs");
    assert!(output.status.success());
    let mut names: Vec<String> = String::from_utf8(output.stdout)
        .expect("UTF-8")
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
    names.sort();
    names
}

#[test]
fn an_ignore_file_leaves_out_what_git_leaves_out() {
    let files = [
        "a.log",
        "keep.log",
        "b.txt",
        "#hash",
        "!bang",
        "sp ace",
        "tail ",
        "tab\u{e9}.rs",
        "build/out.o",
        "src/build/out.o",
        "src/a.log",
        "src/deep/er/a.tmp",
        "src/deep/b.tmp",
        "docs/a/b/c.md",
        "docs/c.md",
        "docs/a/c.md",
        "docs/x.md",
        "x1.c",
        "x2.c",
        "xa.c",
        "x-.c",
        "x].c",
        "x\\.c",
        "star*.c",
        "starry.c",
        "logs/today",
        "logs/keep/me",
        "logs/keep/not",
        "vendor/lib/a.c",
        "vendor/own/a.c",
        "file",
        "dir/file/inner",
        "one/two/three",
        "two/one",
        "Upper.RS",
        "q?.md",
        "qa.md",
    ];
    let rule_sets = [
        "*.log\n!keep.log\n",
        "build/\n",
        "/build/\n",
        "/*.log\n",
        "src/*.log\n",
        "**/build\n",
        "docs/**/c.md\n",
        "docs/**\n!docs/x.md\n",
        "docs/*\n!docs/x.md\n",
        "docs/*/c.md\n",
        "**/deep/**/*.tmp\n",
        "x[0-9].c\n",
        "x[!0-9].c\n",
        "x[^0-9a].c\n",
        "x[]-].c\n",
        "x[\\]].c\n",
        "x[[:alpha:]].c\n",
        "x[[:nosuch:]].c\n",
        "x[1.c\n",
        "x[2-1].c\n",
        "x\\\\.c\n",
        "star\\*.c\n",
        "star*\n",
        "\\#hash\n\\!bang\n",
        "#hash\n",
        "sp ace  \n",
        "tail\\ \n",
        "tail\n",
        "*.txt\r\n",
        "\u{feff}*.txt\n",
        "logs/*\n!logs/keep/\nlogs/keep/not\n",
        "logs/\n!logs/keep/me\n",
        "file/\n",
        "file\n",
        "one/**/three\n",
        "one/**two\n",
        "**\n!*.md\n",
        "/\n",
        "!\n",
        "\n\n   \n",
        "*.rs\n",
        "tab?.rs\n",
        "tab??.rs\n",
        "q\\?.md\n",
        "trailing\\\n",
        "/vendor/*\n!/vendor/own\n",
        "two/\n!one/two/\n",
        "*\n!*/\n!*.md\n",
    ];
    for rules in rule_sets {
        let scratch = Scratch::holding(&files);
        scratch.write(".gitignore", rules.as_bytes());
        let walked = walked(&scratch.0);
        scratch.git_init();
        assert_eq!(walked, listed_by_git(&scratch.0), "{rules:?}");
    }
}

#[test]
fn an_ignore_file_deeper_down_is_read_from_its_own_folder_and_over_those_above() {
    let scratch = Scratch::holding(&[
        "a.log",
        "sub/a.log",
        "sub/b.log",
        "sub/only/x",
        "only/x",
        "sub/deep/a.log",
    ]);
    scratch.write(".gitignore", b"*.log\n");
    scratch.write("sub/.gitignore", b"!a.log\n/only\n");
    scratch.write("sub/deep/.gitignore", b"a.log\n");
    let walked = walked(&scratch.0);
    scratch.git_init();

    assert_eq!(walked, listed_by_git(&scratch.0));
    assert!(walked.contains(&"sub/a.log".to_owned()), "{walked:?}");
}

#[test]
fn what_is_no_source_of_the_folders_is_left_out_with_no_ignore_file_naming_it() {
    let scratch = Scratch::holding(&[
        "main.gd",
        ".editorconfig",
        ".godot/imported/a",
        ".niobe/sessions.db",
        "web/node_modules/dep/index.js",
        "tools/__pycache__/a.pyc",
        "tools/a.py",
        "target/CACHEDIR.TAG",
        "target/debug/build.rs",
        "env/pyvenv.cfg",
        "env/lib/site.py",
        "other/.git/HEAD",
        "other/src/lib.rs",
    ]);

    assert_eq!(
        walked(&scratch.0),
        [".editorconfig", "main.gd", "other/src/lib.rs", "tools/a.py"]
    );
}

#[test]
fn a_folder_marked_a_cache_is_still_read_where_it_is_the_one_asked_for() {
    let scratch = Scratch::holding(&["CACHEDIR.TAG", "a.rs"]);

    assert_eq!(walked(&scratch.0), ["CACHEDIR.TAG", "a.rs"]);
}

#[test]
fn a_link_is_neither_followed_nor_listed_and_an_ignore_file_that_is_one_is_not_read() {
    let scratch = Scratch::holding(&["src/a.rs"]);
    let link = |to: &str, at: &str| {
        std::os::unix::fs::symlink(to, scratch.0.join(at)).expect("a link is made");
    };
    link("..", "src/up");
    link("a.rs", "src/b.rs");
    link("/dev/zero", ".gitignore");

    assert_eq!(walked(&scratch.0), ["src/a.rs"]);
}

#[test]
fn an_ignore_file_that_is_a_fifo_is_not_waited_on() {
    let scratch = Scratch::holding(&["a.rs"]);
    let status = Command::new("mkfifo")
        .arg(scratch.0.join(".gitignore"))
        .status()
        .expect("mkfifo runs");
    assert!(status.success());

    assert_eq!(walked(&scratch.0), ["a.rs"]);
}

#[test]
fn a_folder_not_walked_in_time_is_refused_rather_than_half_listed() {
    let scratch = Scratch::holding(&["a.rs"]);
    let limits = Limits {
        deadline: Duration::ZERO,
        ..Limits::default()
    };

    assert_eq!(
        files_under(&scratch.0, limits),
        Err(FolderError::TimedOut {
            after: Duration::ZERO
        })
    );
}

#[test]
fn a_folder_that_is_not_there_is_an_error() {
    let scratch = Scratch::new();

    assert_eq!(
        files_under(&scratch.0.join("gone"), Limits::default()),
        Err(FolderError::Unreadable(std::io::ErrorKind::NotFound))
    );
}

#[test]
fn a_folder_in_no_repository_is_told_from_a_repository_git_refuses() {
    let scratch = Scratch::holding(&["src/a.rs"]);
    let path = std::env::var_os("PATH");
    let ask = |path: Option<&std::ffi::OsStr>| {
        Git::repository(&scratch.0.join("src"), path, false, Limits::default())
            .map(|found| found.map(|(_, top)| top))
    };
    assert_eq!(ask(path.as_deref()), Ok(None));
    assert_eq!(ask(None), Ok(None), "no git is needed to say so");

    scratch.write(".git", b"gitdir: /nowhere/at/all\n");
    assert!(matches!(ask(path.as_deref()), Err(GitError::Failed { .. })));
    assert_eq!(ask(None), Err(GitError::NotFound));

    fs::remove_file(scratch.0.join(".git")).expect("the file goes");
    scratch.git_init();
    let top = fs::canonicalize(&scratch.0).expect("the scratch is there");
    assert_eq!(ask(path.as_deref()), Ok(Some(top)));
}

/// A bare repository has no `.git` and no work tree: git's error is the
/// answer, and its objects are nobody's source.
#[test]
fn a_bare_repository_is_never_read_as_a_folder() {
    let scratch = Scratch::holding(&["HEAD", "objects/pack/a", "refs/heads/main"]);
    let path = std::env::var_os("PATH");

    let found = Git::repository(&scratch.0, path.as_deref(), false, Limits::default());

    assert!(matches!(found, Err(GitError::Failed { .. })), "{found:?}");
}

#[test]
fn a_repository_the_environment_names_is_never_given_up_for_the_folder() {
    let scratch = Scratch::holding(&["src/a.rs"]);

    let found = Git::repository(&scratch.0, None, true, Limits::default());

    assert!(matches!(found, Err(GitError::NotFound)), "{found:?}");
}

#[test]
fn a_folder_that_cannot_be_opened_is_counted_and_the_rest_read() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::holding(&["src/a.rs", "shut/b.rs"]);
    let shut = scratch.0.join("shut");
    let mode = |mode| fs::set_permissions(&shut, fs::Permissions::from_mode(mode));
    mode(0o000).expect("the folder is shut");
    // Whoever runs the suite as root opens it all the same.
    let opened = fs::read_dir(&shut).is_ok();

    let walked = files_under(&scratch.0, Limits::default());

    mode(0o755).expect("the folder is opened again");
    let walked = walked.expect("the folder is walked");
    assert_eq!(walked.unopened, usize::from(!opened));
    assert_eq!(walked.files.len(), 1 + usize::from(opened));
}
