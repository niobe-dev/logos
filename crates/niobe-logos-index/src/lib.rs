// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The index: a cache of what each file of a repository was read into, by
//! the file's content, and of each repository's files as last indexed.
//!
//! One SQLite file in a directory the caller names — the user's cache
//! directory, never the repository — shared by every repository indexed, so
//! that two worktrees of one repository read each file once. A store is
//! keyed by the SHA-256 of the file's bytes and the version of the reader
//! that read it, and holds what the reader made in the reader's own form,
//! which this crate does not read. Removing the file loses nothing that
//! reading the repository again does not give back.

use std::collections::HashMap;
use std::fmt;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use niobe_logos_core::{CommitId, RepoPath, Sha256};
use rusqlite::{Connection, ErrorCode, OptionalExtension, TransactionBehavior, params};

mod attention;
mod history;

pub use attention::{
    AttentionChange, AttentionPlace, AttentionRead, AttentionTurn, KeptTurn, Spent,
};
pub use history::{HistoryCommit, HistoryPart};

/// What a file was read into, kept by the file's content, the parser
/// version that read it and where the file lies, since a file's parts are
/// named from where it lies: two files of the same bytes in two modules
/// are read into two stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    /// The SHA-256 of the file's bytes.
    pub content: Sha256,
    /// The version of the reader that read it.
    pub parser: String,
    /// Where the file lies, as the reader's language keys it.
    pub place: String,
    /// What it was read into, in the reader's own stored form.
    pub facts: Vec<u8>,
}

/// What a file looked like on disk when it was read, so that a file
/// unchanged since is not read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    /// Its length in bytes.
    pub size: u64,
    /// When its content last changed, in nanoseconds since the epoch.
    pub modified: i64,
    /// When its inode last changed, in nanoseconds since the epoch.
    pub changed: i64,
    /// Its inode number.
    pub inode: u64,
}

/// A file of a repository as last indexed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexed {
    /// Where it is.
    pub path: RepoPath,
    /// The SHA-256 of its bytes, by which its [`Store`] is kept.
    pub content: Sha256,
    /// The version of the reader that read it.
    pub parser: String,
    /// Where it lies, as the reader's language keys it; with `content` and
    /// `parser`, what names its [`Store`].
    pub place: String,
    /// What it looked like on disk when read.
    pub stat: Stat,
    /// Whether its content differs from the commit checked out.
    pub overlaid: bool,
}

/// A file of a repository that was not read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Where it is.
    pub path: RepoPath,
    /// Why it was not read, as the reader said.
    pub why: String,
}

/// A repository's files as last indexed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The commit checked out, or `None` before the first.
    pub head: Option<CommitId>,
    /// When the files were looked at, in nanoseconds since the epoch.
    pub taken: i64,
    /// How many files git listed, those no reader reads among them.
    pub listed: usize,
    /// The files read, in path order once read back.
    pub files: Vec<Indexed>,
    /// The files a reader was handed and did not read.
    pub skipped: Vec<Skipped>,
    /// The manifests listed — each file a language names its packages in
    /// — with the package each named, in path order once read back, which
    /// place every file below them.
    pub manifests: Vec<PackageFile>,
    /// The files listed that no reader reads and that hold code of a kind
    /// Logos names, counted by kind, the most first; `None` where the
    /// snapshot was saved before they were counted, which is not none.
    pub unread: Option<Vec<Unread>>,
    /// The files listed that a generator wrote from a schema, counted by
    /// the schema language, the most first, and read as no language's code;
    /// `None` where the snapshot was saved before they were counted.
    pub generated: Option<Vec<Generated>>,
    /// Each file listed that a generator wrote from a schema, in path
    /// order once read back, with the schema it names; none where the
    /// snapshot was saved before they were kept.
    pub generated_files: Vec<GeneratedFile>,
    /// What an import may name a file of the repository's by other than
    /// its path, in the order each is tried: the `paths` of each
    /// `tsconfig.json` or `jsconfig.json`, and a framework's own; none
    /// where the snapshot was saved before they were kept.
    pub aliases: Vec<ImportAlias>,
}

/// One way an import's specifier is made a path of the repository's: a
/// pattern and one of the paths it stands for, which an alias of several
/// paths has a row each for, in the order they are tried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportAlias {
    /// The folder whose files it is read for, empty for the root's.
    pub scope: String,
    /// The specifier it stands for, holding one `*` where it stands for
    /// any that open and end as it does.
    pub pattern: String,
    /// The path from the repository's root it makes of the specifier, a
    /// `*` in it standing for what the pattern's did.
    pub target: String,
    /// The file it was read from.
    pub config: RepoPath,
}

/// One file a generator wrote from a schema, which no reader reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    /// Where it is.
    pub path: RepoPath,
    /// The SHA-256 of its bytes, so that what a compiler read of it is
    /// kept only while it holds them.
    pub content: Sha256,
    /// The schema its first comments name it generated from, as written
    /// there, from the root the generator was run in rather than the
    /// repository's; `None` where they name none.
    pub schema: Option<RepoPath>,
}

/// How many files listed a generator wrote from one schema language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// The schema language, as its reader is named: `Protobuf`, `GraphQL`.
    pub from: String,
    /// How many files it was written into.
    pub files: usize,
}

/// How many files listed hold code of one kind no reader reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// The kind, as said to the operator: `Kotlin`, `Vue`.
    pub kind: String,
    /// How many files hold it.
    pub files: usize,
}

/// A manifest listed, and the package it names where it names one that
/// could be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageFile {
    /// Where it is.
    pub path: RepoPath,
    /// The package it names.
    pub package: Option<String>,
}

/// What a compiler-grade indexer found of a repository the last time it
/// ran: each file it read, by the content it read, with the indexer's own
/// account of it, which this crate does not read. A repository keeps one
/// for each indexer, so the indexers of two languages answer side by side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Precise {
    /// The program that ran, which keys the answer: a later run of it
    /// replaces this one, and no other indexer's.
    pub indexer: String,
    /// The indexer and its version, as it named itself.
    pub tool: String,
    /// The commit checked out when it ran, or `None` before the first.
    pub head: Option<CommitId>,
    /// When it started, in nanoseconds since the epoch.
    pub taken: i64,
    /// The files, in path order once read back.
    pub files: Vec<PreciseFile>,
}

/// One file as a compiler-grade indexer read it.
/// A compiler-grade indexer's last run, without what it found: what names
/// that answer, since a later run of the indexer replaces it whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreciseRun {
    /// The program that ran.
    pub indexer: String,
    /// The indexer and its version, as it named itself.
    pub tool: String,
    /// The commit checked out when it ran, or `None` before the first.
    pub head: Option<CommitId>,
    /// When it started, in nanoseconds since the epoch.
    pub taken: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreciseFile {
    /// Where it is.
    pub path: RepoPath,
    /// The SHA-256 of the bytes the indexer read, so that a file changed
    /// since is known not to be what it describes.
    pub content: Sha256,
    /// What the indexer found in it, in the reader's own stored form.
    pub document: Vec<u8>,
}

/// The file the index is kept in, in the directory it is opened in.
pub const FILE: &str = "index.sqlite";

/// The version of the tables below. An index of another version is
/// emptied and laid out again, since it is a cache.
const SCHEMA: i64 = 11;

/// How long a writer waits for another to finish before giving up.
const BUSY: Duration = Duration::from_secs(30);

const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS stores (
        content BLOB NOT NULL,
        parser TEXT NOT NULL,
        place TEXT NOT NULL,
        facts BLOB NOT NULL,
        PRIMARY KEY (content, parser, place)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS repositories (
        id INTEGER PRIMARY KEY,
        root BLOB NOT NULL UNIQUE,
        head TEXT,
        taken INTEGER NOT NULL,
        listed INTEGER NOT NULL,
        counted INTEGER NOT NULL DEFAULT 0,
        generated_counted INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS files (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        content BLOB NOT NULL,
        parser TEXT NOT NULL,
        place TEXT NOT NULL,
        size INTEGER NOT NULL,
        modified INTEGER NOT NULL,
        changed INTEGER NOT NULL,
        inode INTEGER NOT NULL,
        overlaid INTEGER NOT NULL,
        PRIMARY KEY (repository, path)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS manifests (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        package TEXT,
        PRIMARY KEY (repository, path)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS unread (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        files INTEGER NOT NULL,
        PRIMARY KEY (repository, kind)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS generated (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        source TEXT NOT NULL,
        files INTEGER NOT NULL,
        PRIMARY KEY (repository, source)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS generated_files (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        content BLOB NOT NULL,
        schema TEXT,
        PRIMARY KEY (repository, path)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS aliases (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        ordinal INTEGER NOT NULL,
        scope TEXT NOT NULL,
        pattern TEXT NOT NULL,
        target TEXT NOT NULL,
        config TEXT NOT NULL,
        PRIMARY KEY (repository, ordinal)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS skipped (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        why TEXT NOT NULL,
        PRIMARY KEY (repository, path)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS precise (
        repository INTEGER NOT NULL REFERENCES repositories (id) ON DELETE CASCADE,
        indexer TEXT NOT NULL,
        tool TEXT NOT NULL,
        head TEXT,
        taken INTEGER NOT NULL,
        PRIMARY KEY (repository, indexer)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS attention_sources (
        repository INTEGER NOT NULL,
        source TEXT NOT NULL,
        mark TEXT NOT NULL,
        PRIMARY KEY (repository, source)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS attention_spent (
        repository INTEGER NOT NULL,
        source TEXT NOT NULL,
        ordinal INTEGER NOT NULL,
        model TEXT NOT NULL,
        input INTEGER NOT NULL,
        output INTEGER NOT NULL,
        cache_write INTEGER NOT NULL,
        cache_read INTEGER NOT NULL,
        PRIMARY KEY (repository, source, ordinal, model)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS attention_places (
        repository INTEGER NOT NULL,
        source TEXT NOT NULL,
        ordinal INTEGER NOT NULL,
        place INTEGER NOT NULL,
        node TEXT NOT NULL,
        file TEXT NOT NULL,
        PRIMARY KEY (repository, source, ordinal, place)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS attention_changes (
        repository INTEGER NOT NULL,
        source TEXT NOT NULL,
        ordinal INTEGER NOT NULL,
        change INTEGER NOT NULL,
        file TEXT,
        added INTEGER,
        removed INTEGER,
        PRIMARY KEY (repository, source, ordinal, change)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS history_commits (
        reader TEXT NOT NULL,
        commit_id TEXT NOT NULL,
        author TEXT NOT NULL,
        at INTEGER NOT NULL,
        subject TEXT NOT NULL,
        unread TEXT,
        PRIMARY KEY (reader, commit_id)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS history_parts (
        reader TEXT NOT NULL,
        commit_id TEXT NOT NULL,
        place INTEGER NOT NULL,
        node TEXT NOT NULL,
        file TEXT NOT NULL,
        added INTEGER NOT NULL,
        removed INTEGER NOT NULL,
        PRIMARY KEY (reader, commit_id, place)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS history_moves (
        reader TEXT NOT NULL,
        commit_id TEXT NOT NULL,
        place INTEGER NOT NULL,
        old TEXT NOT NULL,
        new TEXT NOT NULL,
        PRIMARY KEY (reader, commit_id, place)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS graphs (
        repository INTEGER PRIMARY KEY REFERENCES repositories (id) ON DELETE CASCADE,
        key BLOB NOT NULL,
        graph BLOB NOT NULL
    );
    CREATE TABLE IF NOT EXISTS precise_files (
        repository INTEGER NOT NULL,
        indexer TEXT NOT NULL,
        path TEXT NOT NULL,
        content BLOB NOT NULL,
        document BLOB NOT NULL,
        PRIMARY KEY (repository, indexer, path),
        FOREIGN KEY (repository, indexer) REFERENCES precise (repository, indexer)
            ON DELETE CASCADE
    ) WITHOUT ROWID;
";

/// The layout before each indexer kept an answer of its own, which only
/// rust-analyzer wrote: its answers are carried over as rust-analyzer's,
/// and the stores and history kept, rather than emptied as another layout
/// is.
const BEFORE_INDEXERS: i64 = 3;

/// The layout before the code no reader reads was counted: everything is
/// kept, each snapshot marked as never having counted it.
const BEFORE_UNREAD: i64 = 4;

const FROM_BEFORE_UNREAD: &str = "
    ALTER TABLE repositories ADD COLUMN counted INTEGER NOT NULL DEFAULT 0;
";

/// The layout before the code generated from a schema was counted:
/// everything is kept, each snapshot marked as never having counted it.
const BEFORE_GENERATED: i64 = 5;

const FROM_BEFORE_GENERATED: &str = "
    ALTER TABLE repositories ADD COLUMN generated_counted INTEGER NOT NULL DEFAULT 0;
";

/// The layout before each generated file was kept with the schema it
/// names: everything is kept, and the table is laid out beside the rest.
const BEFORE_GENERATED_FILES: i64 = 6;

/// The layout before the aliases an import may name a file through were
/// kept: everything is kept, and the table is laid out beside the rest.
const BEFORE_ALIASES: i64 = 7;

/// The layout before the attention each turn paid was kept: everything is
/// kept, and the tables are laid out beside the rest.
const BEFORE_ATTENTION: i64 = 8;

/// The layout before the files each turn's edits changed were kept: the
/// turns read are forgotten, so that every source is read again whole with
/// its changes, and the rest is kept.
const BEFORE_CHANGES: i64 = 9;

/// The layout before a repository's graph was kept: everything is kept,
/// and the table is laid out beside the rest.
const BEFORE_GRAPHS: i64 = 10;

const FROM_BEFORE_CHANGES: &str = "
    DELETE FROM attention_places;
    DELETE FROM attention_spent;
    DELETE FROM attention_sources;
";

const FROM_BEFORE_INDEXERS: &str = "
    ALTER TABLE precise_files RENAME TO precise_files_before;
    ALTER TABLE precise RENAME TO precise_before;
";

const CARRIED_OVER: &str = "
    INSERT INTO precise (repository, indexer, tool, head, taken)
        SELECT repository, 'rust-analyzer', tool, head, taken FROM precise_before;
    INSERT INTO precise_files (repository, indexer, path, content, document)
        SELECT repository, 'rust-analyzer', path, content, document FROM precise_files_before;
    DROP TABLE precise_files_before;
    DROP TABLE precise_before;
";

const DROP: &str = "
    DROP TABLE IF EXISTS graphs;
    DROP TABLE IF EXISTS history_moves;
    DROP TABLE IF EXISTS history_parts;
    DROP TABLE IF EXISTS history_commits;
    DROP TABLE IF EXISTS precise_files;
    DROP TABLE IF EXISTS precise;
    DROP TABLE IF EXISTS unread;
    DROP TABLE IF EXISTS aliases;
    DROP TABLE IF EXISTS attention_changes;
    DROP TABLE IF EXISTS attention_places;
    DROP TABLE IF EXISTS attention_spent;
    DROP TABLE IF EXISTS attention_sources;
    DROP TABLE IF EXISTS generated_files;
    DROP TABLE IF EXISTS generated;
    DROP TABLE IF EXISTS skipped;
    DROP TABLE IF EXISTS manifests;
    DROP TABLE IF EXISTS files;
    DROP TABLE IF EXISTS repositories;
    DROP TABLE IF EXISTS stores;
";

/// The index, open: a SQLite file of what each file was read into, by its
/// content, the parser version that read it and where it lies, and of each
/// repository's files as last indexed.
///
/// It is a cache: removing it loses nothing but the time to read the
/// files again. A store is kept whatever snapshot names it, so a branch
/// switched back to reads nothing it has read before.
#[derive(Debug)]
pub struct Index {
    path: PathBuf,
    connection: Connection,
}

impl Index {
    /// Opens the index in `dir`, made for its owner alone where it is not
    /// there. A file there that is no SQLite database is removed and an
    /// empty index laid out, and so is an index of another layout.
    pub fn open(dir: &Path) -> Result<Self, IndexError> {
        let path = dir.join(FILE);
        let failed = |why: &dyn fmt::Display| IndexError::Open {
            path: path.clone(),
            why: why.to_string(),
        };
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|error| failed(&error))?;
        match Self::connect(&path) {
            Err(Failed::NotAnIndex) => {
                for suffix in ["", "-wal", "-shm"] {
                    let mut aside = path.clone().into_os_string();
                    aside.push(suffix);
                    let _ = fs::remove_file(aside);
                }
                Self::connect(&path).map_err(|failure| failed(&failure))
            }
            connected => connected.map_err(|failure| failed(&failure)),
        }
    }

    fn connect(path: &Path) -> Result<Self, Failed> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(BUSY)?;
        write_ahead(&connection)?;
        connection.pragma_update(None, "synchronous", "normal")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let mut index = Self {
            path: path.to_path_buf(),
            connection,
        };
        index.lay_out()?;
        Ok(index)
    }

    /// Lays the tables out where they are not, emptying an index of another
    /// layout, inside one transaction so two processes opening at once lay
    /// it out once.
    fn lay_out(&mut self) -> Result<(), Failed> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 =
            transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let carried = version == BEFORE_INDEXERS;
        let uncounted = carried || version == BEFORE_UNREAD;
        let ungenerated = uncounted || version == BEFORE_GENERATED;
        let kept = ungenerated
            || version == BEFORE_GENERATED_FILES
            || version == BEFORE_ALIASES
            || version == BEFORE_ATTENTION
            || version == BEFORE_CHANGES
            || version == BEFORE_GRAPHS
            || version == SCHEMA;
        if carried {
            transaction.execute_batch(FROM_BEFORE_INDEXERS)?;
        } else if !kept {
            transaction.execute_batch(DROP)?;
        }
        if uncounted {
            transaction.execute_batch(FROM_BEFORE_UNREAD)?;
        }
        if ungenerated {
            transaction.execute_batch(FROM_BEFORE_GENERATED)?;
        }
        if version == BEFORE_CHANGES {
            transaction.execute_batch(FROM_BEFORE_CHANGES)?;
        }
        transaction.pragma_update(None, "user_version", SCHEMA)?;
        transaction.execute_batch(TABLES)?;
        if carried {
            transaction.execute_batch(CARRIED_OVER)?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Where the index's file is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A number that moves whenever another connection commits to the
    /// index, and never for this one's own writes: two readings of it apart
    /// say whether another process wrote the index between them.
    pub fn written_elsewhere(&self) -> Result<i64, IndexError> {
        self.connection
            .pragma_query_value(None, "data_version", |row| row.get(0))
            .map_err(|error| self.failed("read whether another process wrote it", &error))
    }

    /// What `content` was read into by `parser` at `place`, where it is
    /// kept.
    pub fn stored(
        &self,
        content: &Sha256,
        parser: &str,
        place: &str,
    ) -> Result<Option<Vec<u8>>, IndexError> {
        self.connection
            .query_row(
                "SELECT facts FROM stores WHERE content = ?1 AND parser = ?2 AND place = ?3",
                params![content.bytes().as_slice(), parser, place],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| self.failed("read a store", &error))
    }

    /// The repository at `root` as last indexed, its files in path order.
    pub fn snapshot(&self, root: &Path) -> Result<Option<Snapshot>, IndexError> {
        let key = root.as_os_str().as_encoded_bytes();
        let found: Option<(i64, Option<String>, i64, i64, bool, bool)> = self
            .connection
            .query_row(
                "SELECT id, head, taken, listed, counted, generated_counted
                 FROM repositories WHERE root = ?1",
                params![key],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| self.failed("read a repository", &error))?;
        let Some((id, head, taken, listed, counted, generated)) = found else {
            return Ok(None);
        };
        let head = head
            .map(|head| CommitId::new(&head).map_err(|_| self.corrupt("a commit's name")))
            .transpose()?;
        Ok(Some(Snapshot {
            head,
            taken,
            listed: usize::try_from(listed).map_err(|_| self.corrupt("a count"))?,
            files: self.files(id)?,
            skipped: self.skipped(id)?,
            manifests: self.manifests(id)?,
            unread: counted.then(|| self.unread(id)).transpose()?,
            generated: generated.then(|| self.generated(id)).transpose()?,
            generated_files: self.generated_files(id)?,
            aliases: self.aliases(id)?,
        }))
    }

    fn aliases(&self, id: i64) -> Result<Vec<ImportAlias>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the import aliases", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT scope, pattern, target, config FROM aliases
                 WHERE repository = ?1 ORDER BY ordinal",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|error| read(&error))?;
        let mut aliases = Vec::new();
        for row in rows {
            let (scope, pattern, target, config) = row.map_err(|error| read(&error))?;
            aliases.push(ImportAlias {
                scope,
                pattern,
                target,
                config: RepoPath::new(&config).map_err(|_| self.corrupt("an alias's file"))?,
            });
        }
        Ok(aliases)
    }

    fn generated_files(&self, id: i64) -> Result<Vec<GeneratedFile>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the generated files", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT path, content, schema FROM generated_files
                 WHERE repository = ?1 ORDER BY path",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(|error| read(&error))?;
        let mut files = Vec::new();
        for row in rows {
            let (path, content, schema) = row.map_err(|error| read(&error))?;
            files.push(GeneratedFile {
                path: RepoPath::new(&path).map_err(|_| self.corrupt("a path"))?,
                content: sha256(&content).ok_or_else(|| self.corrupt("a content hash"))?,
                schema: schema
                    .map(|schema| RepoPath::new(&schema).map_err(|_| self.corrupt("a schema")))
                    .transpose()?,
            });
        }
        Ok(files)
    }

    fn unread(&self, id: i64) -> Result<Vec<Unread>, IndexError> {
        let counted = self.counted(
            "SELECT kind, files FROM unread WHERE repository = ?1 ORDER BY files DESC, kind",
            id,
            "read the unread code",
        )?;
        Ok(counted
            .into_iter()
            .map(|(kind, files)| Unread { kind, files })
            .collect())
    }

    fn generated(&self, id: i64) -> Result<Vec<Generated>, IndexError> {
        let counted = self.counted(
            "SELECT source, files FROM generated WHERE repository = ?1
             ORDER BY files DESC, source",
            id,
            "read the generated code",
        )?;
        Ok(counted
            .into_iter()
            .map(|(from, files)| Generated { from, files })
            .collect())
    }

    /// The names and counts `query` selects for the repository `id`, in
    /// its order; `doing` says what failed where one cannot be read.
    fn counted(
        &self,
        query: &str,
        id: i64,
        doing: &'static str,
    ) -> Result<Vec<(String, usize)>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed(doing, what);
        let mut statement = self
            .connection
            .prepare(query)
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|error| read(&error))?;
        let mut counted = Vec::new();
        for row in rows {
            let (name, files) = row.map_err(|error| read(&error))?;
            let files = usize::try_from(files).map_err(|_| self.corrupt("a count"))?;
            counted.push((name, files));
        }
        Ok(counted)
    }

    fn files(&self, id: i64) -> Result<Vec<Indexed>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the files", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT path, content, parser, place, size, modified, changed, inode, overlaid
                 FROM files WHERE repository = ?1 ORDER BY path",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id], |row| {
                Ok(Row {
                    path: row.get(0)?,
                    content: row.get(1)?,
                    parser: row.get(2)?,
                    place: row.get(3)?,
                    size: row.get(4)?,
                    modified: row.get(5)?,
                    changed: row.get(6)?,
                    inode: row.get(7)?,
                    overlaid: row.get(8)?,
                })
            })
            .map_err(|error| read(&error))?;
        let mut files = Vec::new();
        for row in rows {
            let row = row.map_err(|error| read(&error))?;
            files.push(self.indexed(row)?);
        }
        Ok(files)
    }

    fn indexed(&self, row: Row) -> Result<Indexed, IndexError> {
        Ok(Indexed {
            path: RepoPath::new(&row.path).map_err(|_| self.corrupt("a path"))?,
            content: sha256(&row.content).ok_or_else(|| self.corrupt("a content hash"))?,
            parser: row.parser,
            place: row.place,
            stat: Stat {
                size: u64::from_ne_bytes(row.size.to_ne_bytes()),
                modified: row.modified,
                changed: row.changed,
                inode: u64::from_ne_bytes(row.inode.to_ne_bytes()),
            },
            overlaid: row.overlaid,
        })
    }

    fn skipped(&self, id: i64) -> Result<Vec<Skipped>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the files skipped", what);
        let mut statement = self
            .connection
            .prepare("SELECT path, why FROM skipped WHERE repository = ?1 ORDER BY path")
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| read(&error))?;
        let mut skipped = Vec::new();
        for row in rows {
            let (path, why) = row.map_err(|error| read(&error))?;
            skipped.push(Skipped {
                path: RepoPath::new(&path).map_err(|_| self.corrupt("a path"))?,
                why,
            });
        }
        Ok(skipped)
    }

    /// The manifests the repository at `root` listed when last indexed,
    /// with what each named, in path order; none where it was never
    /// indexed.
    pub fn manifests_of(&self, root: &Path) -> Result<Vec<PackageFile>, IndexError> {
        let key = root.as_os_str().as_encoded_bytes();
        let id: Option<i64> = self
            .connection
            .query_row(
                "SELECT id FROM repositories WHERE root = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| self.failed("read a repository", &error))?;
        id.map_or_else(|| Ok(Vec::new()), |id| self.manifests(id))
    }

    fn manifests(&self, id: i64) -> Result<Vec<PackageFile>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the manifests", what);
        let mut statement = self
            .connection
            .prepare("SELECT path, package FROM manifests WHERE repository = ?1 ORDER BY path")
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
            })
            .map_err(|error| read(&error))?;
        let mut manifests = Vec::new();
        for row in rows {
            let (path, package) = row.map_err(|error| read(&error))?;
            manifests.push(PackageFile {
                path: RepoPath::new(&path).map_err(|_| self.corrupt("a path"))?,
                package,
            });
        }
        Ok(manifests)
    }

    /// Keeps `stores` and replaces the repository at `root`'s snapshot with
    /// `snapshot`, in one transaction: a process killed on the way, or
    /// another saving at once, leaves the old snapshot or the new, never a
    /// part of either. A snapshot naming a file whose store is neither kept
    /// nor among `stores` is refused, and nothing is saved.
    pub fn save(
        &mut self,
        root: &Path,
        snapshot: &Snapshot,
        stores: &[Store],
    ) -> Result<(), IndexError> {
        let path = self.path.clone();
        let failed = |what: &dyn fmt::Display| IndexError::Sqlite {
            path: path.clone(),
            doing: "save",
            why: what.to_string(),
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| failed(&error))?;
        write(&transaction, root, snapshot, stores).map_err(|failure| match failure {
            Written::Unstored(path) => IndexError::Unstored { path },
            Written::Sqlite(error) => failed(&error),
        })?;
        transaction.commit().map_err(|error| failed(&error))
    }

    /// What each compiler-grade indexer last found of the repository at
    /// `root`, by the indexer's name, each one's files in path order; none
    /// where no indexer has run.
    pub fn precise(&self, root: &Path) -> Result<Vec<Precise>, IndexError> {
        let key = root.as_os_str().as_encoded_bytes();
        let read = |what: &dyn fmt::Display| self.failed("read the compiler tier", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT precise.repository, indexer, tool, precise.head, precise.taken
                 FROM precise JOIN repositories ON repositories.id = precise.repository
                 WHERE root = ?1 ORDER BY indexer",
            )
            .map_err(|error| read(&error))?;
        let found: Vec<(i64, String, String, Option<String>, i64)> = statement
            .query_map(params![key], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .and_then(Iterator::collect)
            .map_err(|error| read(&error))?;
        found
            .into_iter()
            .map(|(id, indexer, tool, head, taken)| {
                let head = head
                    .map(|head| CommitId::new(&head).map_err(|_| self.corrupt("a commit's name")))
                    .transpose()?;
                let files = self.precise_files(id, &indexer)?;
                Ok(Precise {
                    indexer,
                    tool,
                    head,
                    taken,
                    files,
                })
            })
            .collect()
    }

    /// Each compiler-grade indexer's last run over the repository at
    /// `root`, by the indexer's name, without its files: none where no
    /// indexer has run.
    pub fn precise_runs(&self, root: &Path) -> Result<Vec<PreciseRun>, IndexError> {
        let key = root.as_os_str().as_encoded_bytes();
        let read = |what: &dyn fmt::Display| self.failed("read the compiler tier", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT indexer, tool, precise.head, precise.taken
                 FROM precise JOIN repositories ON repositories.id = precise.repository
                 WHERE root = ?1 ORDER BY indexer",
            )
            .map_err(|error| read(&error))?;
        let found: Vec<(String, String, Option<String>, i64)> = statement
            .query_map(params![key], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .and_then(Iterator::collect)
            .map_err(|error| read(&error))?;
        found
            .into_iter()
            .map(|(indexer, tool, head, taken)| {
                let head = head
                    .map(|head| CommitId::new(&head).map_err(|_| self.corrupt("a commit's name")))
                    .transpose()?;
                Ok(PreciseRun {
                    indexer,
                    tool,
                    head,
                    taken,
                })
            })
            .collect()
    }

    /// The graph kept for the repository at `root` under `key`, which
    /// names everything it was built from; `None` where the graph kept was
    /// built from anything else, or none is.
    pub fn kept_graph(&self, root: &Path, key: &Sha256) -> Result<Option<Vec<u8>>, IndexError> {
        self.connection
            .query_row(
                "SELECT graph FROM graphs JOIN repositories ON repositories.id = graphs.repository
                 WHERE root = ?1 AND key = ?2",
                params![root.as_os_str().as_encoded_bytes(), key.bytes().as_slice()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| self.failed("read a kept graph", &error))
    }

    /// Keeps `graph`, built from what `key` names, as the repository at
    /// `root`'s one graph, replacing any kept before. A repository never
    /// indexed is refused.
    pub fn keep_graph(&self, root: &Path, key: &Sha256, graph: &[u8]) -> Result<(), IndexError> {
        let kept = self
            .connection
            .execute(
                "INSERT OR REPLACE INTO graphs (repository, key, graph)
                 SELECT id, ?2, ?3 FROM repositories WHERE root = ?1",
                params![
                    root.as_os_str().as_encoded_bytes(),
                    key.bytes().as_slice(),
                    graph
                ],
            )
            .map_err(|error| self.failed("keep a graph", &error))?;
        match kept {
            0 => Err(IndexError::Unindexed {
                root: root.to_path_buf(),
            }),
            _ => Ok(()),
        }
    }

    fn precise_files(&self, id: i64, indexer: &str) -> Result<Vec<PreciseFile>, IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the compiler tier's files", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT path, content, document FROM precise_files
                 WHERE repository = ?1 AND indexer = ?2 ORDER BY path",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![id, indexer], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(|error| read(&error))?;
        let mut files = Vec::new();
        for row in rows {
            let (path, content, document) = row.map_err(|error| read(&error))?;
            files.push(PreciseFile {
                path: RepoPath::new(&path).map_err(|_| self.corrupt("a path"))?,
                content: sha256(&content).ok_or_else(|| self.corrupt("a content hash"))?,
                document,
            });
        }
        Ok(files)
    }

    /// Replaces what the indexer `precise` names found of the repository at
    /// `root` with `precise`, leaving every other indexer's answer, in one
    /// transaction, as [`Index::save`] does a
    /// snapshot. A repository never indexed is refused, since what the
    /// indexer found is read against the files a snapshot holds.
    pub fn save_precise(&mut self, root: &Path, precise: &Precise) -> Result<(), IndexError> {
        let path = self.path.clone();
        let failed = |what: &dyn fmt::Display| IndexError::Sqlite {
            path: path.clone(),
            doing: "save the compiler tier",
            why: what.to_string(),
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| failed(&error))?;
        let key = root.as_os_str().as_encoded_bytes();
        let id: Option<i64> = transaction
            .query_row(
                "SELECT id FROM repositories WHERE root = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| failed(&error))?;
        let Some(id) = id else {
            return Err(IndexError::Unindexed {
                root: root.to_path_buf(),
            });
        };
        write_precise(&transaction, id, precise).map_err(|error| failed(&error))?;
        transaction.commit().map_err(|error| failed(&error))
    }

    /// Whether SQLite finds the index's file whole.
    pub fn whole_on_disk(&self) -> Result<bool, IndexError> {
        let answer: String = self
            .connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|error| self.failed("check the file", &error))?;
        Ok(answer == "ok")
    }

    fn failed(&self, doing: &'static str, why: &dyn fmt::Display) -> IndexError {
        IndexError::Sqlite {
            path: self.path.clone(),
            doing,
            why: why.to_string(),
        }
    }

    fn corrupt(&self, what: &'static str) -> IndexError {
        IndexError::Corrupt {
            path: self.path.clone(),
            what,
        }
    }
}

/// A row of `files` as SQLite holds it.
struct Row {
    path: String,
    content: Vec<u8>,
    parser: String,
    place: String,
    size: i64,
    modified: i64,
    changed: i64,
    inode: i64,
    overlaid: bool,
}

fn sha256(bytes: &[u8]) -> Option<Sha256> {
    <[u8; 32]>::try_from(bytes).ok().map(Sha256::from_bytes)
}

/// Why a save inside its transaction failed.
enum Written {
    Unstored(String),
    Sqlite(rusqlite::Error),
}

impl From<rusqlite::Error> for Written {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// A row of `files` as it is compared: everything but the repository and
/// the path, which key it.
type FileRow = (Vec<u8>, String, String, i64, i64, i64, i64, bool);

fn file_row(indexed: &Indexed) -> FileRow {
    (
        indexed.content.bytes().to_vec(),
        indexed.parser.clone(),
        indexed.place.clone(),
        i64::from_ne_bytes(indexed.stat.size.to_ne_bytes()),
        indexed.stat.modified,
        indexed.stat.changed,
        i64::from_ne_bytes(indexed.stat.inode.to_ne_bytes()),
        indexed.overlaid,
    )
}

/// Writes `snapshot` over the repository's rows, touching only the rows
/// that differ, since an index brought up to date after one saved file
/// differs from the last in a row or two.
fn write(
    transaction: &Connection,
    root: &Path,
    snapshot: &Snapshot,
    stores: &[Store],
) -> Result<(), Written> {
    let mut keep = transaction.prepare(
        "INSERT OR IGNORE INTO stores (content, parser, place, facts) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for store in stores {
        keep.execute(params![
            store.content.bytes().as_slice(),
            store.parser,
            store.place,
            store.facts
        ])?;
    }
    let id = repository(transaction, root, snapshot)?;
    let mut before: HashMap<String, FileRow> = HashMap::new();
    {
        let mut statement = transaction.prepare(
            "SELECT path, content, parser, place, size, modified, changed, inode, overlaid
             FROM files WHERE repository = ?1",
        )?;
        let rows = statement.query_map(params![id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                ),
            ))
        })?;
        for row in rows {
            let (path, fields) = row?;
            before.insert(path, fields);
        }
    }
    let mut file = transaction.prepare(
        "INSERT INTO files (repository, path, content, parser, place, size, modified, changed, inode, overlaid)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10
         WHERE EXISTS (SELECT 1 FROM stores WHERE content = ?3 AND parser = ?4 AND place = ?5)
         ON CONFLICT (repository, path) DO UPDATE SET
             content = excluded.content, parser = excluded.parser, place = excluded.place,
             size = excluded.size,
             modified = excluded.modified, changed = excluded.changed, inode = excluded.inode,
             overlaid = excluded.overlaid",
    )?;
    for indexed in &snapshot.files {
        let row = file_row(indexed);
        if before.remove(indexed.path.as_str()).as_ref() == Some(&row) {
            continue;
        }
        let (content, parser, place, size, modified, changed, inode, overlaid) = row;
        let written = file.execute(params![
            id,
            indexed.path.as_str(),
            content,
            parser,
            place,
            size,
            modified,
            changed,
            inode,
            overlaid
        ])?;
        if written == 0 {
            return Err(Written::Unstored(indexed.path.as_str().to_owned()));
        }
    }
    let mut gone = transaction.prepare("DELETE FROM files WHERE repository = ?1 AND path = ?2")?;
    for path in before.keys() {
        gone.execute(params![id, path])?;
    }
    transaction.execute("DELETE FROM skipped WHERE repository = ?1", params![id])?;
    let mut skip = transaction
        .prepare("INSERT OR REPLACE INTO skipped (repository, path, why) VALUES (?1, ?2, ?3)")?;
    for skipped in &snapshot.skipped {
        skip.execute(params![id, skipped.path.as_str(), skipped.why])?;
    }
    transaction.execute("DELETE FROM manifests WHERE repository = ?1", params![id])?;
    let mut manifest = transaction.prepare(
        "INSERT OR REPLACE INTO manifests (repository, path, package) VALUES (?1, ?2, ?3)",
    )?;
    for listed in &snapshot.manifests {
        manifest.execute(params![id, listed.path.as_str(), listed.package])?;
    }
    transaction.execute("DELETE FROM unread WHERE repository = ?1", params![id])?;
    let mut unread = transaction
        .prepare("INSERT OR REPLACE INTO unread (repository, kind, files) VALUES (?1, ?2, ?3)")?;
    for counted in snapshot.unread.iter().flatten() {
        let files = i64::try_from(counted.files).unwrap_or(i64::MAX);
        unread.execute(params![id, counted.kind, files])?;
    }
    transaction.execute("DELETE FROM generated WHERE repository = ?1", params![id])?;
    let mut generated = transaction.prepare(
        "INSERT OR REPLACE INTO generated (repository, source, files) VALUES (?1, ?2, ?3)",
    )?;
    for counted in snapshot.generated.iter().flatten() {
        let files = i64::try_from(counted.files).unwrap_or(i64::MAX);
        generated.execute(params![id, counted.from, files])?;
    }
    transaction.execute(
        "DELETE FROM generated_files WHERE repository = ?1",
        params![id],
    )?;
    let mut generated_file = transaction.prepare(
        "INSERT OR REPLACE INTO generated_files (repository, path, content, schema)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for file in &snapshot.generated_files {
        generated_file.execute(params![
            id,
            file.path.as_str(),
            file.content.bytes().as_slice(),
            file.schema.as_ref().map(RepoPath::as_str)
        ])?;
    }
    transaction.execute("DELETE FROM aliases WHERE repository = ?1", params![id])?;
    let mut alias = transaction.prepare(
        "INSERT INTO aliases (repository, ordinal, scope, pattern, target, config)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (ordinal, kept) in snapshot.aliases.iter().enumerate() {
        alias.execute(params![
            id,
            i64::try_from(ordinal).unwrap_or(i64::MAX),
            kept.scope,
            kept.pattern,
            kept.target,
            kept.config.as_str()
        ])?;
    }
    Ok(())
}

/// Replaces one indexer's answer for the repository `id`.
fn write_precise(transaction: &Connection, id: i64, precise: &Precise) -> rusqlite::Result<()> {
    transaction.execute(
        "DELETE FROM precise WHERE repository = ?1 AND indexer = ?2",
        params![id, precise.indexer],
    )?;
    transaction.execute(
        "INSERT INTO precise (repository, indexer, tool, head, taken)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            precise.indexer,
            precise.tool,
            precise.head.as_ref().map(CommitId::as_str),
            precise.taken
        ],
    )?;
    let mut file = transaction.prepare(
        "INSERT OR REPLACE INTO precise_files (repository, indexer, path, content, document)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for one in &precise.files {
        file.execute(params![
            id,
            precise.indexer,
            one.path.as_str(),
            one.content.bytes().as_slice(),
            one.document
        ])?;
    }
    Ok(())
}

/// The repository's row, written with the snapshot's commit, time and
/// count, and its id.
fn repository(transaction: &Connection, root: &Path, snapshot: &Snapshot) -> Result<i64, Written> {
    let key = root.as_os_str().as_encoded_bytes();
    let listed = i64::try_from(snapshot.listed).unwrap_or(i64::MAX);
    let head = snapshot.head.as_ref().map(CommitId::as_str);
    let id = transaction.query_row(
        "INSERT INTO repositories (root, head, taken, listed, counted, generated_counted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (root) DO UPDATE SET
             head = excluded.head, taken = excluded.taken, listed = excluded.listed,
             counted = excluded.counted, generated_counted = excluded.generated_counted
         RETURNING id",
        params![
            key,
            head,
            snapshot.taken,
            listed,
            snapshot.unread.is_some(),
            snapshot.generated.is_some()
        ],
        |row| row.get(0),
    )?;
    Ok(id)
}

/// Why a connection could not be made ready.
enum Failed {
    /// The file is there and is no SQLite database.
    NotAnIndex,
    Sqlite(rusqlite::Error),
}

impl From<rusqlite::Error> for Failed {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase) => Self::NotAnIndex,
            _ => Self::Sqlite(error),
        }
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnIndex => f.write_str("the file is no SQLite database"),
            Self::Sqlite(error) => error.fmt(f),
        }
    }
}

/// Why the index could not be opened, read or saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexError {
    /// The index could not be opened or laid out.
    Open {
        /// The index's file.
        path: PathBuf,
        /// What went wrong.
        why: String,
    },
    /// SQLite refused a read or a write.
    Sqlite {
        /// The index's file.
        path: PathBuf,
        /// What was being done.
        doing: &'static str,
        /// What SQLite said.
        why: String,
    },
    /// The index holds a value no index writes.
    Corrupt {
        /// The index's file.
        path: PathBuf,
        /// What kind of value.
        what: &'static str,
    },
    /// A snapshot names a file whose store is kept nowhere.
    Unstored {
        /// The file.
        path: String,
    },
    /// What a compiler-grade indexer found, or a graph built, was handed in
    /// for a repository the index holds no snapshot of.
    Unindexed {
        /// The repository's root.
        root: PathBuf,
    },
}

impl fmt::Display for IndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { path, why } => {
                write!(
                    f,
                    "{}: the index could not be opened: {why}",
                    path.display()
                )
            }
            Self::Sqlite { path, doing, why } => {
                write!(f, "{}: could not {doing}: {why}", path.display())
            }
            Self::Corrupt { path, what } => write!(
                f,
                "{}: the index holds {what} no index writes; removing the file rebuilds it",
                path.display()
            ),
            Self::Unstored { path } => {
                write!(
                    f,
                    "{path}: the snapshot names it, and no store of it is kept"
                )
            }
            Self::Unindexed { root } => write!(
                f,
                "{}: not indexed yet, so what was handed in has nothing to be read against",
                root.display()
            ),
        }
    }
}

impl std::error::Error for IndexError {}

/// Puts the index in write-ahead-log mode, as every connection to it asks.
///
/// SQLite answers a change of journal mode that meets another connection's
/// lock with busy at once, without the busy handler, so two processes
/// opening a new index together would fail one of them; the change is asked
/// again until the busy timeout runs out.
fn write_ahead(connection: &Connection) -> Result<(), rusqlite::Error> {
    let started = Instant::now();
    loop {
        match connection.pragma_update(None, "journal_mode", "wal") {
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == ErrorCode::DatabaseBusy && started.elapsed() < BUSY =>
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            done => return done,
        }
    }
}
