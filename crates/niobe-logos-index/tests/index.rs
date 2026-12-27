// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The index on a real SQLite file: what is saved reads back, a reopened
//! index is the one closed, a file that is no index is set aside, and two
//! writers, or one killed mid-write, leave a whole index.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use niobe_logos_core::{CommitId, RepoPath, Sha256};
use niobe_logos_index::{
    AttentionChange, AttentionPlace, AttentionRead, AttentionTurn, Generated, GeneratedFile,
    HistoryCommit, HistoryPart, ImportAlias, Index, IndexError, Indexed, KeptTurn, PackageFile,
    Precise, PreciseFile, PreciseRun, Skipped, Snapshot, Spent, Stat, Store, Unread,
};

/// A directory of its own under the system's temporary directory, taken
/// away when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!(
            "logos-index-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&at).expect("a scratch directory is made");
        Self(at)
    }

    fn cache(&self) -> PathBuf {
        self.0.join("cache")
    }

    fn open(&self) -> Index {
        Index::open(&self.cache()).expect("the index opens")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Where every file of these tests lies, as a language keys it.
const PLACE: &str = "4:demo";

fn hash(text: &str) -> Sha256 {
    Sha256::of(text.as_bytes())
}

fn store(text: &str) -> Store {
    Store {
        content: hash(text),
        parser: "rust/1".to_owned(),
        place: PLACE.to_owned(),
        facts: format!("facts of {text}").into_bytes(),
    }
}

fn indexed(path: &str, text: &str) -> Indexed {
    Indexed {
        path: RepoPath::new(path).expect("a path"),
        content: hash(text),
        parser: "rust/1".to_owned(),
        place: PLACE.to_owned(),
        stat: Stat {
            size: text.len() as u64,
            modified: 1_700_000_000_000_000_000,
            changed: 1_700_000_000_000_000_001,
            inode: u64::MAX - 1,
        },
        overlaid: path.ends_with("b.rs"),
    }
}

fn snapshot(files: &[(&str, &str)]) -> Snapshot {
    Snapshot {
        head: Some(CommitId::new(&"a".repeat(64)).expect("a commit")),
        taken: 1_700_000_000_500_000_000,
        listed: files.len() + 3,
        files: files
            .iter()
            .map(|(path, text)| indexed(path, text))
            .collect(),
        skipped: vec![Skipped {
            path: RepoPath::new("big.rs").expect("a path"),
            why: "past the size read".to_owned(),
        }],
        unread: Some(vec![
            Unread {
                kind: "Kotlin".to_owned(),
                files: 2,
            },
            Unread {
                kind: "Vue".to_owned(),
                files: 1,
            },
        ]),
        generated: Some(vec![Generated {
            from: "Protobuf".to_owned(),
            files: 3,
        }]),
        generated_files: vec![
            GeneratedFile {
                path: RepoPath::new("gen/shapes.pb.go").expect("a path"),
                content: Sha256::of(b"// source: shapes/v1/shapes.proto"),
                schema: Some(RepoPath::new("shapes/v1/shapes.proto").expect("a path")),
            },
            GeneratedFile {
                path: RepoPath::new("gen/shapes_pb2.py").expect("a path"),
                content: Sha256::of(b"# no source named"),
                schema: None,
            },
        ],
        aliases: vec![
            ImportAlias {
                scope: String::new(),
                pattern: "@shapes/*".to_owned(),
                target: "packages/shapes/src/*".to_owned(),
                config: RepoPath::new("tsconfig.json").expect("a path"),
            },
            ImportAlias {
                scope: "app".to_owned(),
                pattern: "$lib".to_owned(),
                target: "app/src/lib".to_owned(),
                config: RepoPath::new("app/svelte.config.js").expect("a path"),
            },
        ],
        manifests: vec![
            PackageFile {
                path: RepoPath::new("package.json").expect("a path"),
                package: None,
            },
            PackageFile {
                path: RepoPath::new("packages/a/package.json").expect("a path"),
                package: Some("@scope/a".to_owned()),
            },
        ],
    }
}

fn stores(files: &[(&str, &str)]) -> Vec<Store> {
    files.iter().map(|(_, text)| store(text)).collect()
}

const ROOT: &str = "/work/repository";

#[test]
fn a_store_saved_is_found_by_its_content_parser_and_place_and_no_other() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];

    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("the index saves");

    assert_eq!(
        index
            .stored(&hash("fn a() {}"), "rust/1", PLACE)
            .expect("the index reads"),
        Some(b"facts of fn a() {}".to_vec())
    );
    assert_eq!(
        index
            .stored(&hash("fn a() {}"), "rust/2", PLACE)
            .expect("reads"),
        None
    );
    assert_eq!(
        index
            .stored(&hash("other"), "rust/1", PLACE)
            .expect("reads"),
        None
    );
    assert_eq!(
        index
            .stored(&hash("fn a() {}"), "rust/1", "5:other")
            .expect("reads"),
        None
    );
}

#[test]
fn the_same_bytes_at_two_places_are_kept_as_two_stores_each_file_naming_its_own() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let text = "pub fn same() {}";
    let at = |path: &str, place: &str| Indexed {
        place: place.to_owned(),
        ..indexed(path, text)
    };
    let kept = |place: &str| Store {
        place: place.to_owned(),
        facts: format!("facts at {place}").into_bytes(),
        ..store(text)
    };
    let mut both = snapshot(&[]);
    both.files = vec![at("src/a.rs", "1:p/1:a"), at("src/b.rs", "1:p/1:b")];

    index
        .save(Path::new(ROOT), &both, &[kept("1:p/1:a"), kept("1:p/1:b")])
        .expect("the index saves");

    let read = index
        .snapshot(Path::new(ROOT))
        .expect("the index reads")
        .expect("the repository is indexed");
    let facts: Vec<Option<Vec<u8>>> = read
        .files
        .iter()
        .map(|file| {
            index
                .stored(&file.content, &file.parser, &file.place)
                .expect("reads")
        })
        .collect();
    assert_eq!(
        facts,
        [
            Some(b"facts at 1:p/1:a".to_vec()),
            Some(b"facts at 1:p/1:b".to_vec())
        ]
    );
}

#[test]
fn a_file_whose_place_no_store_is_kept_at_is_refused() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let mut elsewhere = snapshot(&files);
    elsewhere.files[0].place = "5:other".to_owned();

    let saved = index.save(Path::new(ROOT), &elsewhere, &stores(&files));

    assert!(saved.is_err(), "{saved:?}");
    assert_eq!(index.snapshot(Path::new(ROOT)).expect("reads"), None);
}

#[test]
fn a_snapshot_reads_back_as_saved_its_files_in_path_order() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("src/b.rs", "fn b() {}"), ("a.rs", "fn a() {}")];
    let saved = snapshot(&files);

    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("the index saves");

    let mut expected = saved;
    expected.files.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        index.snapshot(Path::new(ROOT)).expect("the index reads"),
        Some(expected)
    );
    assert_eq!(
        index.snapshot(Path::new("/elsewhere")).expect("reads"),
        None
    );
}

#[test]
fn a_later_snapshot_replaces_the_earlier_whole() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let first = [("a.rs", "fn a() {}"), ("gone.rs", "fn gone() {}")];
    let second = [("a.rs", "fn a() { 2 }")];
    index
        .save(Path::new(ROOT), &snapshot(&first), &stores(&first))
        .expect("saves");

    let mut later = snapshot(&second);
    later.head = None;
    later.skipped.clear();
    later.manifests.truncate(1);
    index
        .save(Path::new(ROOT), &later, &stores(&second))
        .expect("saves");

    assert_eq!(index.snapshot(Path::new(ROOT)).expect("reads"), Some(later));
    assert!(
        index
            .stored(&hash("fn gone() {}"), "rust/1", PLACE)
            .expect("reads")
            .is_some(),
        "a store outlives the snapshot that named it, for the next branch that holds it"
    );
}

#[test]
fn two_repositories_keep_their_own_snapshots_and_share_the_stores() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");

    index
        .save(Path::new("/work/worktree"), &snapshot(&files), &[])
        .expect("a snapshot whose stores are already kept saves without them");

    assert_eq!(
        index.snapshot(Path::new("/work/worktree")).expect("reads"),
        index.snapshot(Path::new(ROOT)).expect("reads")
    );
}

#[test]
fn a_snapshot_naming_a_store_nobody_kept_is_refused_and_nothing_is_saved() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}"), ("b.rs", "fn b() {}")];

    let error = index
        .save(Path::new(ROOT), &snapshot(&files), &[store("fn a() {}")])
        .expect_err("b.rs's store is kept nowhere");

    assert!(error.to_string().contains("b.rs"), "{error}");
    assert_eq!(index.snapshot(Path::new(ROOT)).expect("reads"), None);
    assert_eq!(
        index
            .stored(&hash("fn a() {}"), "rust/1", PLACE)
            .expect("reads"),
        None
    );
}

#[test]
fn an_index_reopened_is_the_one_closed() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}")];
    {
        let mut index = scratch.open();
        index
            .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
            .expect("saves");
    }

    let index = scratch.open();

    assert_eq!(
        index.snapshot(Path::new(ROOT)).expect("reads"),
        Some(snapshot(&files))
    );
}

#[test]
fn a_file_that_is_no_index_is_replaced_by_an_empty_one() {
    let scratch = Scratch::new();
    fs::create_dir_all(scratch.cache()).expect("the cache directory is made");
    fs::write(
        scratch.cache().join("index.sqlite"),
        b"not a database at all, just text\n",
    )
    .expect("written");

    let index = scratch.open();

    assert_eq!(index.snapshot(Path::new(ROOT)).expect("reads"), None);
}

#[test]
fn an_index_laid_out_by_another_version_is_emptied() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    drop(index);
    rusqlite::Connection::open(scratch.cache().join("index.sqlite"))
        .expect("the file opens")
        .pragma_update(None, "user_version", 99)
        .expect("the version is set");

    let index = scratch.open();

    assert_eq!(index.snapshot(Path::new(ROOT)).expect("reads"), None);
    assert_eq!(
        index
            .stored(&hash("fn a() {}"), "rust/1", PLACE)
            .expect("reads"),
        None
    );
}

#[test]
fn the_index_keeps_to_the_directory_it_is_given_and_its_owner() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");

    let mode = fs::metadata(scratch.cache())
        .expect("made")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    let outside: Vec<_> = fs::read_dir(&scratch.0)
        .expect("lists")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert_eq!(outside, ["cache"]);
    assert_eq!(index.path(), scratch.cache().join("index.sqlite"));
}

/// The two snapshots a writer saves in turn, large enough that a kill
/// lands in the middle of saving one.
fn precise(files: &[(&str, &str)]) -> Precise {
    precise_by("rust-analyzer", files)
}

/// What the indexer `indexer` found of `files`.
fn precise_by(indexer: &str, files: &[(&str, &str)]) -> Precise {
    Precise {
        indexer: indexer.to_owned(),
        tool: format!("{indexer} 1.0.0"),
        head: Some(CommitId::new(&"b".repeat(64)).expect("a commit")),
        taken: 1_700_000_000_900_000_000,
        files: files
            .iter()
            .map(|(path, text)| PreciseFile {
                path: RepoPath::new(path).expect("a path"),
                content: hash(text),
                document: format!("document of {text}").into_bytes(),
            })
            .collect(),
    }
}

#[test]
fn what_the_compiler_tier_found_reads_back_as_saved_its_files_in_path_order() {
    let scratch = Scratch::new();
    let files = [("b.rs", "fn b() {}"), ("a.rs", "fn a() {}")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    assert_eq!(index.precise(Path::new(ROOT)).expect("reads"), []);

    index
        .save_precise(Path::new(ROOT), &precise(&files))
        .expect("saves");

    let mut expected = precise(&files);
    expected.files.reverse();
    assert_eq!(index.precise(Path::new(ROOT)).expect("reads"), [expected]);
}

#[test]
fn a_later_run_of_the_compiler_tier_replaces_the_earlier_whole_and_a_snapshot_keeps_it() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}"), ("b.rs", "fn b() {}")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    index
        .save_precise(Path::new(ROOT), &precise(&files))
        .expect("saves");

    let later = precise(&[("c.rs", "fn c() {}")]);
    index.save_precise(Path::new(ROOT), &later).expect("saves");
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");

    assert_eq!(index.precise(Path::new(ROOT)).expect("reads"), [later]);
}

#[test]
fn the_compiler_tier_of_a_repository_never_indexed_is_refused_and_nothing_is_saved() {
    let scratch = Scratch::new();
    let mut index = scratch.open();

    let refused = index.save_precise(Path::new(ROOT), &precise(&[("a.rs", "fn a() {}")]));

    assert!(
        matches!(refused, Err(IndexError::Unindexed { ref root }) if root == Path::new(ROOT)),
        "{refused:?}"
    );
    assert_eq!(index.precise(Path::new(ROOT)).expect("reads"), []);
}

#[test]
fn each_indexer_keeps_its_own_answer_and_a_later_run_of_one_replaces_only_its_own() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}"), ("b.py", "def b(): pass")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    let rust = precise_by("rust-analyzer", &files[..1]);
    let python = precise_by("scip-python", &files[1..]);
    index.save_precise(Path::new(ROOT), &rust).expect("saves");
    index.save_precise(Path::new(ROOT), &python).expect("saves");

    assert_eq!(
        index.precise(Path::new(ROOT)).expect("reads"),
        [rust.clone(), python]
    );

    let later = precise_by("scip-python", &[("c.py", "def c(): pass")]);
    index.save_precise(Path::new(ROOT), &later).expect("saves");
    assert_eq!(
        index.precise(Path::new(ROOT)).expect("reads"),
        [rust, later]
    );
}

/// The layout the index had before each indexer kept an answer of its own:
/// one compiler answer a repository, which rust-analyzer alone wrote.
const EARLIER: &str = "
    PRAGMA user_version = 3;
    CREATE TABLE stores (
        content BLOB NOT NULL, parser TEXT NOT NULL, place TEXT NOT NULL,
        facts BLOB NOT NULL, PRIMARY KEY (content, parser, place)
    ) WITHOUT ROWID;
    CREATE TABLE repositories (
        id INTEGER PRIMARY KEY, root BLOB NOT NULL UNIQUE, head TEXT,
        taken INTEGER NOT NULL, listed INTEGER NOT NULL
    );
    CREATE TABLE precise (
        repository INTEGER PRIMARY KEY REFERENCES repositories (id) ON DELETE CASCADE,
        tool TEXT NOT NULL, head TEXT, taken INTEGER NOT NULL
    );
    CREATE TABLE precise_files (
        repository INTEGER NOT NULL REFERENCES precise (repository) ON DELETE CASCADE,
        path TEXT NOT NULL, content BLOB NOT NULL, document BLOB NOT NULL,
        PRIMARY KEY (repository, path)
    ) WITHOUT ROWID;
    INSERT INTO stores VALUES (x'01', 'rust/2', '4:demo', x'02');
    INSERT INTO repositories VALUES (1, CAST('/work/demo' AS BLOB), NULL, 5, 1);
    INSERT INTO precise VALUES (1, 'rust-analyzer 1.91.0', NULL, 7);
";

#[test]
fn an_index_of_the_earlier_layout_keeps_its_stores_and_rust_analyzers_answer() {
    let scratch = Scratch::new();
    fs::create_dir_all(scratch.cache()).expect("the cache directory is made");
    let file = scratch.cache().join("index.sqlite");
    let earlier = rusqlite::Connection::open(&file).expect("an earlier index is made");
    earlier.execute_batch(EARLIER).expect("laid out as it was");
    let content = hash("fn a() {}");
    earlier
        .execute(
            "INSERT INTO precise_files VALUES (1, 'a.rs', ?1, x'03')",
            [content.bytes().as_slice()],
        )
        .expect("a file of the compiler's");
    drop(earlier);

    let index = scratch.open();

    assert_eq!(
        index.precise(Path::new("/work/demo")).expect("reads"),
        [Precise {
            indexer: "rust-analyzer".to_owned(),
            tool: "rust-analyzer 1.91.0".to_owned(),
            head: None,
            taken: 7,
            files: vec![PreciseFile {
                path: RepoPath::new("a.rs").expect("a path"),
                content,
                document: vec![3],
            }],
        }]
    );
    let kept: i64 = rusqlite::Connection::open(&file)
        .expect("opens")
        .query_row("SELECT count(*) FROM stores", [], |row| row.get(0))
        .expect("counts");
    assert_eq!(kept, 1, "the stores read before are kept");
}

#[test]
fn an_index_laid_out_before_unread_code_was_counted_keeps_its_snapshot_and_says_it_was_not() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let saved = snapshot(&files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves");
    drop(index);
    let file = scratch.cache().join("index.sqlite");
    rusqlite::Connection::open(&file)
        .expect("opens")
        .execute_batch(
            "DROP TABLE unread;
             DROP TABLE generated;
             DROP TABLE generated_files;
             DROP TABLE aliases;
             ALTER TABLE repositories DROP COLUMN counted;
             ALTER TABLE repositories DROP COLUMN generated_counted;
             PRAGMA user_version = 4;",
        )
        .expect("laid out as before unread code was counted");

    let index = scratch.open();

    let read = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("the snapshot is kept");
    assert_eq!(read.unread, None, "never counted, which is not none");
    assert_eq!(read.generated, None, "never counted either");
    assert_eq!(read.files, saved.files);
}

#[test]
fn an_index_laid_out_before_generated_code_was_counted_keeps_its_unread_code_and_says_it_was_not() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let saved = snapshot(&files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves");
    drop(index);
    let file = scratch.cache().join("index.sqlite");
    rusqlite::Connection::open(&file)
        .expect("opens")
        .execute_batch(
            "DROP TABLE generated;
             DROP TABLE generated_files;
             DROP TABLE aliases;
             ALTER TABLE repositories DROP COLUMN generated_counted;
             PRAGMA user_version = 5;",
        )
        .expect("laid out as before generated code was counted");

    let index = scratch.open();

    let read = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("the snapshot is kept");
    assert_eq!(read.generated, None, "never counted, which is not none");
    assert_eq!(read.unread, saved.unread);
    assert_eq!(read.files, saved.files);
}

#[test]
fn an_index_laid_out_before_generated_files_were_kept_keeps_its_snapshot_with_none() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let saved = snapshot(&files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves");
    drop(index);
    let file = scratch.cache().join("index.sqlite");
    rusqlite::Connection::open(&file)
        .expect("opens")
        .execute_batch(
            "DROP TABLE generated_files;
             DROP TABLE aliases;
             PRAGMA user_version = 6;",
        )
        .expect("laid out as before generated files were kept");

    let mut index = scratch.open();

    let read = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("the snapshot is kept");
    assert_eq!(read.generated_files, Vec::new());
    assert_eq!(read.generated, saved.generated);
    assert_eq!(read.files, saved.files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves into the table laid out");
    let again = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("saved");
    assert_eq!(again.generated_files, saved.generated_files);
}

#[test]
fn an_index_laid_out_before_aliases_were_kept_keeps_its_snapshot_with_none() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let saved = snapshot(&files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves");
    drop(index);
    let file = scratch.cache().join("index.sqlite");
    rusqlite::Connection::open(&file)
        .expect("opens")
        .execute_batch(
            "DROP TABLE aliases;
             PRAGMA user_version = 7;",
        )
        .expect("laid out as before aliases were kept");

    let mut index = scratch.open();

    let read = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("the snapshot is kept");
    assert_eq!(read.aliases, Vec::new());
    assert_eq!(read.generated_files, saved.generated_files);
    assert_eq!(read.files, saved.files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves into the table laid out");
    let again = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("saved");
    assert_eq!(again.aliases, saved.aliases);
}

#[test]
fn an_index_laid_out_before_changes_were_kept_reads_every_turn_again_and_keeps_the_rest() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let saved = snapshot(&files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves");
    index
        .save_attention(
            Path::new(ROOT),
            &[AttentionRead {
                source: "niobe:1".to_owned(),
                mark: "7".to_owned(),
                from: 0,
                turns: vec![turn(0, &[("opus", 5)], &["a.rs"])],
            }],
        )
        .expect("saves");
    drop(index);
    let file = scratch.cache().join("index.sqlite");
    rusqlite::Connection::open(&file)
        .expect("opens")
        .execute_batch(
            "DROP TABLE attention_changes;
             PRAGMA user_version = 9;",
        )
        .expect("laid out as before changes were kept");

    let index = scratch.open();

    assert_eq!(
        index.attention(Path::new(ROOT)).expect("reads"),
        [],
        "the turns read without their changes are forgotten"
    );
    assert_eq!(
        index.attention_marks(Path::new(ROOT)).expect("reads"),
        HashMap::new(),
        "so every source is read again from its start"
    );
    let read = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("the snapshot is kept");
    assert_eq!(read.files, saved.files);
}

fn turns() -> [Vec<(String, String)>; 2] {
    [0, 1].map(|turn| {
        (0..3000)
            .map(|n| (format!("src/m{n}.rs"), format!("fn f{n}() {{ {turn} }}")))
            .collect()
    })
}

fn borrowed(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect()
}

/// Not a test of its own: the writer the tests below start in a process of
/// its own, saving `LOGOS_INDEX_SAVES` snapshots, or forever.
#[test]
fn writer_started_by_another_test() {
    let Some(cache) = std::env::var_os("LOGOS_INDEX_WRITER") else {
        return;
    };
    let saves: usize = std::env::var("LOGOS_INDEX_SAVES")
        .ok()
        .and_then(|saves| saves.parse().ok())
        .unwrap_or(usize::MAX);
    let mut index = Index::open(Path::new(&cache)).expect("the index opens");
    let turns = turns();
    for n in 0..saves {
        let files = borrowed(&turns[n % 2]);
        index
            .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
            .expect("the index saves");
    }
}

fn writer(cache: &Path, saves: Option<usize>) -> std::process::Child {
    let mut command = Command::new(std::env::current_exe().expect("the test binary is known"));
    command
        .args(["--exact", "writer_started_by_another_test", "--nocapture"])
        .env("LOGOS_INDEX_WRITER", cache)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(saves) = saves {
        command.env("LOGOS_INDEX_SAVES", saves.to_string());
    }
    command.spawn().expect("the writer starts")
}

/// Whether the index holds nothing, or one of the writer's snapshots whole.
fn whole(index: &Index) -> bool {
    let read = index.snapshot(Path::new(ROOT)).expect("the index reads");
    let turns = turns();
    read.is_none_or(|read| {
        turns.iter().any(|files| {
            read == snapshot(&borrowed(files)) || {
                let mut sorted = snapshot(&borrowed(files));
                sorted.files.sort_by(|a, b| a.path.cmp(&b.path));
                read == sorted
            }
        })
    })
}

#[test]
fn two_processes_saving_at_once_both_end_with_a_whole_index() {
    let scratch = Scratch::new();
    drop(scratch.open());

    let first = writer(&scratch.cache(), Some(3));
    let second = writer(&scratch.cache(), Some(4));
    let ended = [first, second].map(|child| child.wait_with_output().expect("waited"));

    assert!(
        ended.iter().all(|output| output.status.success()),
        "{ended:?}"
    );
    let index = scratch.open();
    assert!(
        index.whole_on_disk().expect("checked"),
        "SQLite finds the file whole"
    );
    assert!(whole(&index));
    assert!(index.snapshot(Path::new(ROOT)).expect("reads").is_some());
}

#[test]
fn a_writer_killed_mid_save_leaves_the_old_snapshot_or_the_new() {
    let scratch = Scratch::new();
    drop(scratch.open());

    for (round, wait) in [37, 120, 75, 250, 15, 180, 95, 300, 55, 140]
        .into_iter()
        .enumerate()
    {
        let mut child = writer(&scratch.cache(), None);
        std::thread::sleep(Duration::from_millis(wait));
        child.kill().expect("the writer is killed");
        child.wait().expect("the writer is reaped");

        let index = scratch.open();
        assert!(index.whole_on_disk().expect("checked"), "round {round}");
        assert!(whole(&index), "round {round}");
    }
}

#[test]
fn many_opening_a_new_index_at_once_each_open_it() {
    for round in 0..40 {
        let scratch = Scratch::new();
        let dir = scratch.0.join(format!("round-{round}"));
        let ready = std::sync::Barrier::new(8);
        let opened: Vec<Result<(), String>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        ready.wait();
                        Index::open(&dir)
                            .map(drop)
                            .map_err(|error| error.to_string())
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("an opening ends"))
                .collect()
        });
        for one in opened {
            assert_eq!(one, Ok(()), "round {round}");
        }
    }
}

fn read_commit(id: char, parts: &[(&str, u64)], moves: &[(&str, &str)]) -> HistoryCommit {
    HistoryCommit {
        id: CommitId::new(&id.to_string().repeat(40)).expect("40 hex digits"),
        author: "Ada".to_owned(),
        at: 1_700_000_000,
        subject: format!("fix: {id}"),
        parts: parts
            .iter()
            .map(|(node, added)| HistoryPart {
                node: (*node).to_owned(),
                file: "src/lib.rs".to_owned(),
                added: *added,
                removed: 1,
            })
            .collect(),
        moves: moves
            .iter()
            .map(|(old, new)| ((*old).to_owned(), (*new).to_owned()))
            .collect(),
        unread: None,
    }
}

#[test]
fn what_a_reader_found_of_each_commit_is_read_back_by_name_and_reader() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let a = read_commit('a', &[("b", 3), ("a", 2)], &[("old", "new")]);
    let b = read_commit('b', &[], &[]);
    let mut unread = read_commit('c', &[], &[]);
    unread.unread = Some("too large".to_owned());
    index
        .save_history("rust/2 units", &[a.clone(), b.clone(), unread.clone()])
        .expect("the history is kept");
    let asked = [b.id.clone(), a.id.clone(), unread.id.clone()];
    let missing = CommitId::new(&"d".repeat(40)).expect("40 hex digits");
    drop(index);
    let index = scratch.open();
    assert_eq!(
        index
            .history(
                "rust/2 units",
                &[asked.as_slice(), std::slice::from_ref(&missing)].concat()
            )
            .expect("the history reads"),
        [Some(b), Some(a.clone()), Some(unread), None],
        "in the order asked, parts and moves in the order kept"
    );
    assert_eq!(
        index
            .history("rust/3 units", std::slice::from_ref(&a.id))
            .expect("the history reads"),
        [None],
        "another reader has read nothing"
    );
}

#[test]
fn a_commit_kept_again_replaces_what_was_kept_of_it() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let first = read_commit('a', &[("x", 1), ("y", 1)], &[("p", "q")]);
    let again = read_commit('a', &[("z", 5)], &[]);
    index.save_history("r", &[first]).expect("kept");
    index
        .save_history("r", std::slice::from_ref(&again))
        .expect("kept again");
    assert_eq!(
        index
            .history("r", std::slice::from_ref(&again.id))
            .expect("reads"),
        [Some(again)]
    );
}

fn turn(ordinal: u64, spent: &[(&str, u64)], places: &[&str]) -> AttentionTurn {
    AttentionTurn {
        ordinal,
        spent: spent
            .iter()
            .map(|(model, tokens)| Spent {
                model: (*model).to_owned(),
                input: *tokens,
                output: tokens * 2,
                cache_write: tokens * 3,
                cache_read: tokens * 4,
            })
            .collect(),
        places: places
            .iter()
            .map(|place| AttentionPlace {
                node: (*place).to_owned(),
                file: (*place).to_owned(),
            })
            .collect(),
        changes: Vec::new(),
    }
}

fn changed(mut turn: AttentionTurn, changes: &[(&str, Option<(u64, u64)>)]) -> AttentionTurn {
    turn.changes = changes
        .iter()
        .map(|(file, lines)| AttentionChange {
            file: Some((*file).to_owned()).filter(|file| !file.is_empty()),
            lines: *lines,
        })
        .collect();
    turn
}

fn kept(source: &str, turn: AttentionTurn) -> KeptTurn {
    KeptTurn {
        source: source.to_owned(),
        turn,
    }
}

#[test]
fn the_attention_of_each_turn_reads_back_by_source_and_ordinal_with_its_places_and_changes_in_order()
 {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}")];
    let mut index = scratch.open();
    let none = index.attention(Path::new(ROOT)).expect("reads");
    assert_eq!(none, [], "a repository never indexed has none");
    let read = [AttentionRead {
        source: "niobe:1".to_owned(),
        mark: "7".to_owned(),
        from: 0,
        turns: vec![
            turn(1, &[("opus", 10)], &[]),
            changed(
                turn(0, &[("opus", 5), ("haiku", 1)], &["b.rs", "a.rs", "b.rs"]),
                &[("b.rs", Some((3, 1))), ("a.rs", None), ("", Some((0, 2)))],
            ),
        ],
    }];
    assert!(
        index.save_attention(Path::new(ROOT), &read).is_err(),
        "a repository never indexed is refused"
    );
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");

    index.save_attention(Path::new(ROOT), &read).expect("saves");

    let mut first = changed(
        turn(0, &[("haiku", 1), ("opus", 5)], &["b.rs", "a.rs", "b.rs"]),
        &[("b.rs", Some((3, 1))), ("a.rs", None), ("", Some((0, 2)))],
    );
    first.spent.sort_by(|a, b| a.model.cmp(&b.model));
    assert_eq!(
        index.attention(Path::new(ROOT)).expect("reads"),
        [
            kept("niobe:1", first),
            kept("niobe:1", turn(1, &[("opus", 10)], &[]))
        ]
    );
    assert_eq!(
        index.attention_marks(Path::new(ROOT)).expect("reads"),
        [("niobe:1".to_owned(), "7".to_owned())]
            .into_iter()
            .collect()
    );
}

#[test]
fn a_source_read_again_from_a_turn_replaces_that_turn_and_every_one_after_it() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    let first = |source: &str, mark: &str, from, turns| AttentionRead {
        source: source.to_owned(),
        mark: mark.to_owned(),
        from,
        turns,
    };
    index
        .save_attention(
            Path::new(ROOT),
            &[
                first(
                    "claude:s",
                    "1",
                    0,
                    vec![
                        turn(0, &[("opus", 1)], &["a.rs"]),
                        changed(
                            turn(1, &[("opus", 2)], &["a.rs"]),
                            &[("a.rs", Some((1, 0)))],
                        ),
                        changed(
                            turn(2, &[("opus", 3)], &["a.rs"]),
                            &[("a.rs", Some((2, 0)))],
                        ),
                    ],
                ),
                first("niobe:1", "1", 0, vec![turn(0, &[("opus", 9)], &[])]),
            ],
        )
        .expect("saves");

    index
        .save_attention(
            Path::new(ROOT),
            &[first(
                "claude:s",
                "2",
                1,
                vec![turn(1, &[("opus", 20)], &["b.rs"])],
            )],
        )
        .expect("saves");

    assert_eq!(
        index.attention(Path::new(ROOT)).expect("reads"),
        [
            kept("claude:s", turn(0, &[("opus", 1)], &["a.rs"])),
            kept("claude:s", turn(1, &[("opus", 20)], &["b.rs"])),
            kept("niobe:1", turn(0, &[("opus", 9)], &[])),
        ]
    );
    assert_eq!(
        index.attention_marks(Path::new(ROOT)).expect("reads")["claude:s"],
        "2"
    );
}

#[test]
fn each_compiler_run_is_listed_without_its_files() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}"), ("b.py", "def b(): pass")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    assert_eq!(index.precise_runs(Path::new(ROOT)).expect("reads"), []);
    let python = precise_by("scip-python", &files[1..]);
    let rust = precise_by("rust-analyzer", &files[..1]);
    index.save_precise(Path::new(ROOT), &python).expect("saves");
    index.save_precise(Path::new(ROOT), &rust).expect("saves");

    let runs = index.precise_runs(Path::new(ROOT)).expect("reads");

    let run = |precise: &Precise| PreciseRun {
        indexer: precise.indexer.clone(),
        tool: precise.tool.clone(),
        head: precise.head.clone(),
        taken: precise.taken,
    };
    assert_eq!(runs, [run(&rust), run(&python)], "by the indexer's name");
}

#[test]
fn a_graph_kept_reads_back_under_its_key_and_under_no_other() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    let key = hash("the files as read");
    assert_eq!(
        index.kept_graph(Path::new(ROOT), &key).expect("reads"),
        None
    );

    index
        .keep_graph(Path::new(ROOT), &key, b"a graph")
        .expect("kept");

    assert_eq!(
        index.kept_graph(Path::new(ROOT), &key).expect("reads"),
        Some(b"a graph".to_vec())
    );
    assert_eq!(
        index
            .kept_graph(Path::new(ROOT), &hash("the files as they are now"))
            .expect("reads"),
        None,
        "a graph of other files is never read back"
    );
    assert_eq!(
        index
            .kept_graph(Path::new("/elsewhere"), &key)
            .expect("reads"),
        None
    );
}

#[test]
fn a_graph_kept_again_replaces_the_one_before_and_a_new_snapshot_keeps_it() {
    let scratch = Scratch::new();
    let files = [("a.rs", "fn a() {}")];
    let mut index = scratch.open();
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");
    let before = hash("before");
    let after = hash("after");
    index
        .keep_graph(Path::new(ROOT), &before, b"one")
        .expect("kept");

    index
        .keep_graph(Path::new(ROOT), &after, b"two")
        .expect("kept");
    index
        .save(Path::new(ROOT), &snapshot(&files), &stores(&files))
        .expect("saves");

    assert_eq!(
        index.kept_graph(Path::new(ROOT), &before).expect("reads"),
        None
    );
    assert_eq!(
        index.kept_graph(Path::new(ROOT), &after).expect("reads"),
        Some(b"two".to_vec())
    );
    let graphs: i64 = rusqlite::Connection::open(scratch.cache().join("index.sqlite"))
        .expect("opens")
        .query_row("SELECT count(*) FROM graphs", [], |row| row.get(0))
        .expect("counts");
    assert_eq!(graphs, 1, "one graph is kept for a repository");
}

#[test]
fn a_graph_of_a_repository_never_indexed_is_refused_and_nothing_kept() {
    let scratch = Scratch::new();
    let index = scratch.open();
    let key = hash("files");

    let refused = index.keep_graph(Path::new(ROOT), &key, b"a graph");

    assert!(
        matches!(refused, Err(IndexError::Unindexed { ref root }) if root == Path::new(ROOT)),
        "{refused:?}"
    );
    assert_eq!(
        index.kept_graph(Path::new(ROOT), &key).expect("reads"),
        None
    );
}

#[test]
fn an_index_laid_out_before_graphs_were_kept_keeps_the_rest_and_keeps_one_after() {
    let scratch = Scratch::new();
    let mut index = scratch.open();
    let files = [("a.rs", "fn a() {}")];
    let saved = snapshot(&files);
    index
        .save(Path::new(ROOT), &saved, &stores(&files))
        .expect("saves");
    drop(index);
    let file = scratch.cache().join("index.sqlite");
    rusqlite::Connection::open(&file)
        .expect("opens")
        .execute_batch(
            "DROP TABLE graphs;
             PRAGMA user_version = 10;",
        )
        .expect("laid out as before graphs were kept");

    let index = scratch.open();

    let read = index
        .snapshot(Path::new(ROOT))
        .expect("reads")
        .expect("the snapshot is kept");
    assert_eq!(read.files, saved.files);
    let key = hash("files");
    index
        .keep_graph(Path::new(ROOT), &key, b"a graph")
        .expect("kept in the table laid out");
    assert_eq!(
        index.kept_graph(Path::new(ROOT), &key).expect("reads"),
        Some(b"a graph".to_vec())
    );
}
