// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A repository's history read from the real `git`: the commits, what each
//! changed in each file and the versions before and after, against a
//! repository whose configuration names programs to run.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use niobe_logos_core::ids::CommitId;
use niobe_logos_repo::{BlobId, Commit, Git, Limits};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-history-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(at.join("repo")).expect("a scratch directory is made");
        let scratch = Self(at);
        scratch.git(&["init", "-q", "-b", "main"]);
        scratch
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

    /// Runs the real `git` in the repository, away from the operator's own
    /// configuration, and gives what it wrote.
    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.repo())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Ada")
            .env("GIT_AUTHOR_EMAIL", "ada@example.com")
            .env("GIT_AUTHOR_DATE", "1700000000 +0000")
            .env("GIT_COMMITTER_NAME", "Ada")
            .env("GIT_COMMITTER_EMAIL", "ada@example.com")
            .env("GIT_COMMITTER_DATE", "1700000000 +0000")
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", "maintenance.auto")
            .env("GIT_CONFIG_VALUE_0", "false")
            .env("GIT_CONFIG_KEY_1", "gc.auto")
            .env("GIT_CONFIG_VALUE_1", "0")
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?} succeeds");
        String::from_utf8(output.stdout).expect("git writes UTF-8 here")
    }

    fn commit(&self, message: &str) -> CommitId {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", message]);
        CommitId::new(self.git(&["rev-parse", "HEAD"]).trim()).expect("a commit's name")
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

/// Five commits and a merge: a file added, edited, renamed with an edit, a
/// binary file and a file whose name git quotes.
fn history() -> (Scratch, Vec<CommitId>) {
    let scratch = Scratch::new();
    scratch.write("src/lib.rs", b"pub fn a() {}\n\npub fn b() {}\n");
    scratch.write("README.md", b"# Units\n");
    let added = scratch.commit("feat: add a and b");
    scratch.write(
        "src/lib.rs",
        b"pub fn a() -> u8 {\n    1\n}\n\npub fn b() {}\n",
    );
    let edited = scratch.commit("fix: a returns one");
    scratch.git(&["checkout", "-q", "-b", "side"]);
    scratch.write("notes.md", b"side\n");
    let side = scratch.commit("docs: a note");
    scratch.git(&["checkout", "-q", "main"]);
    scratch.git(&["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    scratch.git(&["mv", "src/lib.rs", "src/core.rs"]);
    scratch.write(
        "src/core.rs",
        b"pub fn a() -> u8 {\n    1\n}\n\npub fn b() {}\n\npub fn c() {}\n",
    );
    let renamed = scratch.commit("refactor: core holds them");
    scratch.write("data.bin", b"\x00\x01\x02binary\x00");
    scratch.write("café.rs", "fn é() {}\n".as_bytes());
    let binary = scratch.commit("chore: data");
    (scratch, vec![binary, renamed, side, edited, added])
}

/// A commit on top carrying a signature, which git hands the configured
/// signature program to check wherever it is asked to show signatures.
fn signed(scratch: &Scratch) {
    scratch.write("signed.md", b"signed\n");
    scratch.git(&["add", "-A"]);
    let tree = scratch.git(&["write-tree"]);
    let parent = scratch.git(&["rev-parse", "HEAD"]);
    let object = format!(
        "tree {}\nparent {}\nauthor Ada <ada@example.com> 1700000000 +0000\n\
         committer Ada <ada@example.com> 1700000000 +0000\n\
         gpgsig -----BEGIN PGP SIGNATURE-----\n \n AAAA\n -----END PGP SIGNATURE-----\n\n\
         docs: signed\n",
        tree.trim(),
        parent.trim()
    );
    let file = scratch.0.join("commit.txt");
    fs::write(&file, object).expect("the commit is written");
    let file = file.to_str().expect("a UTF-8 path");
    let made = scratch.git(&["hash-object", "-t", "commit", "-w", file]);
    scratch.git(&["update-ref", "HEAD", made.trim()]);
}

fn read(git: &Git, scratch: &Scratch, ids: &[CommitId]) -> Vec<Commit> {
    git.read_commits(&scratch.repo(), ids, Limits::default())
        .expect("git reads the commits")
}

#[test]
fn the_commits_are_listed_newest_first_with_merges_left_out() {
    let (scratch, ids) = history();
    let git = real_git();
    let (listed, total) = git
        .commits(&scratch.repo(), 100, Limits::default())
        .expect("git lists the commits");
    let mut by_time = listed.clone();
    by_time.sort();
    let mut expected = ids.clone();
    expected.sort();
    assert_eq!(by_time, expected, "every commit but the merge");
    assert_eq!(total, 5);
    assert_eq!(listed.first(), ids.first(), "the newest first");
    let (two, total) = git
        .commits(&scratch.repo(), 2, Limits::default())
        .expect("git lists the commits");
    assert_eq!(two.len(), 2);
    assert_eq!(total, 5, "the count is of all of them");
}

#[test]
fn each_commit_says_what_it_changed_in_each_file_and_the_versions_on_either_side() {
    let (scratch, ids) = history();
    let git = real_git();
    let commits = read(&git, &scratch, &ids);
    assert_eq!(
        commits
            .iter()
            .map(|c| c.subject.as_str())
            .collect::<Vec<_>>(),
        [
            "chore: data",
            "refactor: core holds them",
            "docs: a note",
            "fix: a returns one",
            "feat: add a and b"
        ]
    );
    assert!(
        commits
            .iter()
            .all(|c| c.author == "Ada" && c.at == 1_700_000_000)
    );

    let added = &commits[4];
    let files: Vec<(Option<&str>, Option<&str>)> = added
        .files
        .iter()
        .map(|f| {
            (
                f.before.as_ref().map(|v| v.path.as_str()),
                f.after.as_ref().map(|v| v.path.as_str()),
            )
        })
        .collect();
    assert_eq!(
        files,
        [(None, Some("README.md")), (None, Some("src/lib.rs"))]
    );
    assert_eq!(added.files[1].hunks.len(), 1);
    assert_eq!(
        (
            added.files[1].hunks[0].new_first,
            added.files[1].hunks[0].new_count
        ),
        (1, 3)
    );

    let edited = &commits[3];
    let hunk = edited.files[0].hunks[0];
    assert_eq!(
        (
            hunk.old_first,
            hunk.old_count,
            hunk.new_first,
            hunk.new_count
        ),
        (1, 1, 1, 3),
        "line 1 became lines 1 to 3"
    );

    let renamed = &commits[1];
    let file = &renamed.files[0];
    assert_eq!(
        (
            file.before.as_ref().map(|v| v.path.as_str()),
            file.after.as_ref().map(|v| v.path.as_str())
        ),
        (Some("src/lib.rs"), Some("src/core.rs")),
        "a rename is one file, before and after"
    );
    assert_eq!(
        file.hunks
            .iter()
            .map(|h| (h.old_first, h.old_count, h.new_first, h.new_count))
            .collect::<Vec<_>>(),
        [(5, 0, 6, 2)]
    );

    let binary = &commits[0];
    let named: BTreeMap<&str, (bool, usize)> = binary
        .files
        .iter()
        .filter_map(|f| {
            let path = f.after.as_ref()?.path.as_str();
            Some((path, (f.binary, f.hunks.len())))
        })
        .collect();
    assert_eq!(named.get("data.bin"), Some(&(true, 0)));
    assert_eq!(
        named.get("café.rs"),
        Some(&(false, 1)),
        "a quoted name is read back"
    );
}

#[test]
fn the_lines_each_file_gained_and_lost_are_those_git_numstat_counts() {
    let (scratch, ids) = history();
    let git = real_git();
    for commit in read(&git, &scratch, &ids) {
        let mut counted: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for file in &commit.files {
            let path = file
                .after
                .as_ref()
                .or(file.before.as_ref())
                .expect("a side")
                .path
                .as_str()
                .to_owned();
            let added = file.hunks.iter().map(|h| h.new_count).sum::<usize>();
            let removed = file.hunks.iter().map(|h| h.old_count).sum::<usize>();
            counted.insert(path, (added, removed));
        }
        let numstat = scratch.git(&[
            "-c",
            "core.quotePath=false",
            "show",
            "--numstat",
            "-M",
            "--format=",
            "-z",
            commit.id.as_str(),
        ]);
        let mut expected: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let mut fields = numstat.split('\0').filter(|f| !f.is_empty());
        while let Some(head) = fields.next() {
            let mut counts = head.split('\t');
            let added = counts.next().expect("added").trim_start_matches('\n');
            let removed = counts.next().expect("removed");
            let path = match counts.next() {
                Some(path) if !path.is_empty() => path.to_owned(),
                _ => {
                    let _from = fields.next();
                    fields.next().expect("the path renamed to").to_owned()
                }
            };
            let count = |n: &str| n.parse::<usize>().unwrap_or(0);
            expected.insert(path, (count(added), count(removed)));
        }
        assert_eq!(counted, expected, "{}", commit.subject);
    }
}

#[test]
fn a_files_bytes_are_read_by_name_and_one_past_the_size_asked_is_not() {
    let (scratch, ids) = history();
    let git = real_git();
    let commits = read(&git, &scratch, &ids[..2]);
    let core = commits[1].files[0].after.clone().expect("core.rs after");
    let lib = commits[1].files[0].before.clone().expect("lib.rs before");
    let missing = BlobId::new(&"e".repeat(core.blob.as_str().len())).expect("a name");
    let read = git
        .blobs(
            &scratch.repo(),
            &[core.blob.clone(), missing, lib.blob.clone()],
            1024,
            Limits::default(),
        )
        .expect("git reads the bytes");
    assert_eq!(
        read,
        [
            Some(b"pub fn a() -> u8 {\n    1\n}\n\npub fn b() {}\n\npub fn c() {}\n".to_vec()),
            None,
            Some(b"pub fn a() -> u8 {\n    1\n}\n\npub fn b() {}\n".to_vec()),
        ]
    );
    let small = git
        .blobs(&scratch.repo(), &[core.blob], 10, Limits::default())
        .expect("git reads the bytes");
    assert_eq!(small, [None]);
}

#[test]
fn a_repositorys_configuration_cannot_make_reading_its_history_run_a_program() {
    let (scratch, ids) = history();
    signed(&scratch);
    let ran = scratch.0.join("ran");
    let script = scratch.0.join("program.sh");
    fs::write(
        &script,
        format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\ncat\n", ran.display()),
    )
    .expect("the program is written");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("it is made runnable");
    let program = script.to_str().expect("a UTF-8 path");
    for (key, value) in [
        ("diff.external", program),
        ("core.pager", program),
        ("pager.log", program),
        ("diff.code.textconv", program),
        ("diff.code.command", program),
        ("gpg.program", program),
        ("gpg.ssh.program", program),
        ("log.showSignature", "true"),
        ("core.fsmonitor", program),
        ("diff.submodule", "diff"),
        ("log.showRoot", "false"),
        ("diff.renames", "false"),
        ("diff.noprefix", "true"),
        ("color.ui", "always"),
        ("i18n.logOutputEncoding", "ISO-8859-1"),
    ] {
        scratch.git(&["config", key, value]);
    }
    scratch.write(".gitattributes", b"*.rs diff=code\n");
    let git = real_git();
    let (listed, _) = git
        .commits(&scratch.repo(), 100, Limits::default())
        .expect("git lists the commits");
    let commits = read(&git, &scratch, &listed);
    let blobs: Vec<BlobId> = commits
        .iter()
        .flat_map(|c| &c.files)
        .filter_map(|f| f.after.as_ref().map(|v| v.blob.clone()))
        .collect();
    let _ = git
        .blobs(&scratch.repo(), &blobs, 1024, Limits::default())
        .expect("git reads the bytes");
    let _ = git
        .after(&scratch.repo(), &ids[4], Limits::default())
        .expect("git lists what came after");
    assert!(!ran.exists(), "no program the configuration names ran");
    assert_eq!(commits.len(), 6);
    let added = commits.last().expect("the first commit");
    assert_eq!(added.files.len(), 2, "the root commit's change is read");
    assert_eq!(
        commits[2].files[0].before.as_ref().map(|v| v.path.as_str()),
        Some("src/lib.rs"),
        "a rename is still found"
    );
    assert_eq!(
        commits[2].files[0].hunks.len(),
        1,
        "the change to a file with a text converter is still read as text"
    );
}

#[test]
fn what_came_after_a_commit_is_listed_newest_first() {
    let (scratch, ids) = history();
    let after = real_git()
        .after(&scratch.repo(), &ids[3], Limits::default())
        .expect("git lists what came after");
    let mut got = after.clone();
    got.sort();
    let mut expected = vec![ids[0].clone(), ids[1].clone(), ids[2].clone()];
    expected.sort();
    assert_eq!(got, expected);
}
