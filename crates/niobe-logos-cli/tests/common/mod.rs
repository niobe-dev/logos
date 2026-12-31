// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Scratch repositories for the index's tests, and the questions an index
//! is held to answering the same however it was built.

#![allow(
    dead_code,
    reason = "each test binary uses the helpers it needs and not the others"
)]

pub mod deciding;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use niobe_logos_cli::indexing::{self, Listed, Report};
use niobe_logos_index::Index;
use niobe_logos_repo::{Git, Limits};
use niobe_logos_syntax::{FileItems, Languages, PARSER, ReadFile, resolve};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends, holding a repository and a cache apart.
pub struct Scratch {
    at: PathBuf,
    name: &'static str,
}

impl Scratch {
    pub fn new() -> Self {
        Self::named("repo")
    }

    /// A scratch whose repository's directory is called `name`, which is
    /// the package a Python file directly under it is read as part of.
    pub fn named(name: &'static str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(at.join(name)).expect("a scratch directory is made");
        let at = fs::canonicalize(&at).expect("the scratch directory is there");
        Self { at, name }
    }

    pub fn repo(&self) -> PathBuf {
        self.at.join(self.name)
    }

    pub fn cache(&self, name: &str) -> PathBuf {
        self.at.join(name)
    }

    pub fn write(&self, path: &str, bytes: &[u8]) {
        let at = self.repo().join(path);
        if let Some(parent) = at.parent() {
            fs::create_dir_all(parent).expect("a directory is made");
        }
        fs::write(at, bytes).expect("a file is written");
    }

    /// Runs the real `git` in the repository, away from the operator's own
    /// configuration. A repository made with `init` is given, in its own
    /// configuration, the identity [`Scratch::commit_all`] commits under,
    /// so that `logos`, which reads the operator's identity from git as a
    /// commit would, reads that one wherever the suite runs.
    pub fn git(&self, args: &[&str]) {
        self.git_alone(args);
        if args.first() == Some(&"init") {
            self.git_alone(&["config", "user.name", "A"]);
            self.git_alone(&["config", "user.email", "a@example.com"]);
        }
    }

    fn git_alone(&self, args: &[&str]) {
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
            .stdout(std::process::Stdio::null())
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?} succeeds");
    }

    pub fn commit_all(&self) {
        self.git(&["add", "-A"]);
        self.git(&[
            "-c",
            "user.name=A",
            "-c",
            "user.email=a@example.com",
            "commit",
            "-qm",
            "files",
        ]);
    }

    /// Dates every file of the repository an hour back, as files are that
    /// were not saved a moment ago, so the index trusts their stat.
    pub fn age(&self) {
        let back = SystemTime::now() - Duration::from_secs(3600);
        for path in files_under(&self.repo()) {
            fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(back))
                .expect("a file's time is set");
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.at);
    }
}

/// Every file under `dir`, `.git` left out.
pub fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).expect("the directory lists") {
            let entry = entry.expect("an entry");
            let path = entry.path();
            let kind = entry.file_type().expect("a type");
            if kind.is_dir() && entry.file_name() != ".git" {
                pending.push(path);
            } else if kind.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

pub fn git() -> Git {
    Git::find(std::env::var_os("PATH").as_deref()).expect("git is on this machine's PATH")
}

pub fn now() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("the clock is past the epoch")
            .as_nanos(),
    )
    .expect("the time fits")
}

pub fn listed(root: &Path) -> Listed {
    indexing::ask(Some(&git()), root).expect("git answers")
}

pub fn index_into(cache: &Path, root: &Path, listed: &Listed) -> Report {
    index_at(cache, root, listed, now())
}

/// Indexes as [`index_into`] does, the index taken to look at the files at
/// `at`, in nanoseconds since the epoch, rather than when the scheduler got
/// to it, so a test of how near a file's modification time it looked holds
/// however loaded the machine is.
pub fn index_at(cache: &Path, root: &Path, listed: &Listed, at: i64) -> Report {
    let mut index = Index::open(cache).expect("the index opens");
    indexing::index(root, listed, &mut index, at, &Languages::built_in())
        .expect("the repository indexes")
}

/// The modification time of the file at `path` in the repository, in
/// nanoseconds since the epoch, as the index reads it.
pub fn modified(root: &Path, path: &str) -> i64 {
    let at = fs::symlink_metadata(root.join(path))
        .expect("the file is there")
        .modified()
        .expect("the file has a modification time")
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("the file was modified after the epoch");
    i64::try_from(at.as_nanos()).expect("the time fits")
}

/// What the index says of the repository at `root`, as text: the commit,
/// each file with its content and whether it lies over the commit, each
/// part of each file read back from its store, and each use the files'
/// parts make joined to the part it reaches. Two indexes of one repository
/// answer these alike however each was built.
pub fn answers(cache: &Path, root: &Path) -> Vec<String> {
    let index = Index::open(cache).expect("the index opens");
    let snapshot = index
        .snapshot(root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let mut out = vec![
        format!("head {:?}", snapshot.head),
        format!("listed {}", snapshot.listed),
    ];
    let mut read = Vec::new();
    for file in &snapshot.files {
        out.push(format!(
            "file {} {} overlaid {}",
            file.path.as_str(),
            file.content,
            file.overlaid
        ));
        let stored = index
            .stored(&file.content, PARSER, &file.place)
            .expect("the index reads")
            .expect("each file's store is kept");
        let items = FileItems::decode(&stored).expect("a store reads back");
        for item in items.items() {
            out.push(format!(
                "part {} {} {:?} {}-{}",
                file.path.as_str(),
                item.symbol(),
                item.kind(),
                item.span().first_line(),
                item.span().last_line()
            ));
        }
        read.push((file.path.clone(), items));
    }
    for skipped in &snapshot.skipped {
        out.push(format!("skipped {} {}", skipped.path.as_str(), skipped.why));
    }
    let files: Vec<ReadFile<'_>> = read
        .iter()
        .map(|(path, items)| ReadFile { path, items })
        .collect();
    let resolution = resolve(&files);
    for resolved in resolution.resolved() {
        out.push(format!("use {resolved:?}"));
    }
    out.push(format!(
        "unresolved {} ambiguous {}",
        resolution.unresolved(),
        resolution.ambiguous()
    ));
    out
}

/// The syntax crate's fixture, laid out as a crate of the repository.
pub fn lay_out_fixture(scratch: &Scratch) {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../niobe-logos-syntax/tests/fixtures/shapes");
    for file in [
        "src/lib.rs",
        "src/read.rs",
        "src/read/uses.rs",
        "Cargo.toml",
    ] {
        let bytes = fs::read(fixture.join(file)).expect("the fixture is checked in");
        scratch.write(&format!("crates/shapes/{file}"), &bytes);
    }
}

/// Writes `text` to `path` as a program, through a `sh` of its own.
///
/// Linux refuses to run a file any process holds open for writing
/// (`ETXTBSY`), and a process another test thread forks while this one
/// holds the file open keeps the descriptor until it runs its own program,
/// so a program written here and run at once fails now and then. Written
/// by `sh`, the descriptor is never this process's to hand on.
pub fn write_executable(path: &Path, text: &str) {
    let mut sh = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("sh starts");
    sh.stdin
        .take()
        .expect("its input is piped")
        .write_all(text.as_bytes())
        .expect("the program is handed to sh");
    assert!(
        sh.wait().expect("sh ends").success(),
        "the program is written"
    );
}

/// The sessions Niobe and the CLI recorded of one repository, which the
/// attention and the node answer are read from.
fn attention_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/attention")
}

/// Every file under `dir`, by its path from it.
fn under(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut walk = vec![dir.to_path_buf()];
    while let Some(at) = walk.pop() {
        for entry in fs::read_dir(&at).expect("the fixture is there") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk.push(path);
            } else {
                let written = path
                    .strip_prefix(dir)
                    .expect("under the fixture")
                    .to_string_lossy()
                    .into_owned();
                found.push((written, path));
            }
        }
    }
    found
}

/// The fixture's repository laid out and committed, with Niobe's store in it
/// where `niobe` says, and the CLI's transcripts under a config directory of
/// the scratch's own; that directory.
pub fn lay_out_attention(scratch: &Scratch, niobe: bool) -> PathBuf {
    scratch.git(&["init", "-q"]);
    for (written, path) in under(&attention_fixture().join("repo")) {
        scratch.write(&written, &fs::read(path).expect("a fixture file"));
    }
    scratch.commit_all();
    scratch.age();
    let root = scratch.repo();
    let rooted = |text: String| text.replace("{root}", &root.to_string_lossy());
    if niobe {
        scratch.write(".niobe/.gitignore", b"*\n");
        let dump =
            fs::read_to_string(attention_fixture().join("niobe-sessions.sql")).expect("the dump");
        rusqlite::Connection::open(root.join(".niobe/sessions.db"))
            .expect("the store opens")
            .execute_batch(&rooted(dump))
            .expect("the dump loads");
    }
    let config = scratch.cache("claude");
    let projects =
        niobe_logos_cli::attention::claude::directory(&root, Some(config.clone().into()), None)
            .expect("a directory");
    for (written, path) in under(&attention_fixture().join("claude")) {
        let at = projects.join(written);
        fs::create_dir_all(at.parent().expect("a folder")).expect("made");
        fs::write(at, rooted(fs::read_to_string(path).expect("a transcript"))).expect("written");
    }
    config
}

/// The Rust files `source` lists, with their bytes.
pub fn rust_of(source: &Path) -> Vec<(String, Vec<u8>)> {
    let texts: Vec<(String, Vec<u8>)> = git()
        .list(source, Limits::default())
        .expect("git lists the source tree")
        .paths()
        .iter()
        .map(|path| path.as_str().to_owned())
        .filter(|path| path.ends_with(".rs"))
        .filter_map(|path| fs::read(source.join(&path)).ok().map(|bytes| (path, bytes)))
        .collect();
    assert!(!texts.is_empty(), "the source tree holds Rust files");
    texts
}

/// Commits what `scratch` holds and dates it an hour back, as a working
/// tree's files are that were not saved a moment ago, then has git note
/// the new dates, as any `git status` run in a checkout does; otherwise
/// every question the index asks has git hash every file again, which no
/// checkout in use does.
pub fn settle(scratch: &Scratch) {
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch.age();
    scratch.git(&["update-index", "-q", "--refresh"]);
}

/// Lays out a copy of `source`'s Rust files.
pub fn copied(scratch: &Scratch, source: &Path) -> Vec<String> {
    let written = rust_of(source)
        .into_iter()
        .map(|(path, text)| {
            scratch.write(&path, &text);
            path
        })
        .collect();
    settle(scratch);
    written
}
