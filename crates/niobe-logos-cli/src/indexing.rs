// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Indexing a repository: git's list of its files, each file a language
//! claims read where it changed since the last index and parsed, in that
//! language, where its content was never parsed before, and the snapshot
//! saved whole.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::ops::Range;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use niobe_logos_core::{CommitId, RepoPath, Sha256};
use niobe_logos_index::{
    Generated, GeneratedFile, Index, IndexError, Indexed, PackageFile, Skipped, Snapshot, Stat,
    Store, Unread,
};
use niobe_logos_repo::{FolderError, Git, GitError, Limits, Root, files_under};
use niobe_logos_syntax::{
    FileItems, Language, Languages, Place, Reading, Surroundings, SyntaxError,
};

/// How long after a file's modification time the index must have looked at
/// it for an unchanged stat to be trusted: a file written again within the
/// same tick of a coarse clock keeps its stat, so a file modified this close
/// to when it was looked at is read again.
const GRACE: i64 = 2_000_000_000;

/// The most of a manifest read for the package it names: a `package.json`
/// is a few kilobytes, and one larger than this names no package read.
const MANIFEST_MOST: u64 = 1 << 20;

/// What there is to read: the files, those lying over the commit, and the
/// commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Every file git lists, or the folder holds where it is in no
    /// repository, sorted.
    pub paths: Vec<RepoPath>,
    /// The files whose content differs from the commit, sorted.
    pub changed: Vec<RepoPath>,
    /// The commit checked out, or `None` before the first and where there
    /// is no repository.
    pub head: Option<CommitId>,
    /// How many folders could not be opened where there is no repository;
    /// git does not count those it passes over.
    pub unopened: usize,
}

/// What [`Listed`] holds of `root`: asked of `git`, three questions at once,
/// or, where it is a folder in no repository, walked on the disk, with no
/// commit for a file to lie over.
pub fn ask(git: Option<&Git>, root: &Path) -> Result<Listed, IndexingError> {
    let limits = Limits::default();
    let Some(git) = git else {
        let walked = files_under(root, limits).map_err(IndexingError::Folder)?;
        return Ok(Listed {
            paths: walked.files,
            changed: Vec::new(),
            head: None,
            unopened: walked.unopened,
        });
    };
    let (paths, changed, head) = thread::scope(|scope| {
        let changed = thread::Builder::new().spawn_scoped(scope, || git.changed(root, limits));
        let head = thread::Builder::new().spawn_scoped(scope, || git.head(root, limits));
        let paths = git.list(root, limits);
        let changed = match changed {
            Ok(handle) => handle.join().ok(),
            Err(_) => Some(git.changed(root, limits)),
        };
        let head = match head {
            Ok(handle) => handle.join().ok(),
            Err(_) => Some(git.head(root, limits)),
        };
        (paths, changed, head)
    });
    let panicked = |asked: &str| {
        IndexingError::Git(GitError::Io {
            command: asked.to_owned(),
            kind: std::io::ErrorKind::Other,
        })
    };
    Ok(Listed {
        paths: paths.map_err(IndexingError::Git)?.paths().to_vec(),
        changed: changed
            .ok_or_else(|| panicked("git status"))?
            .map_err(IndexingError::Git)?,
        head: head
            .ok_or_else(|| panicked("git rev-parse"))?
            .map_err(IndexingError::Git)?,
        unopened: 0,
    })
}

/// What an index run did, file by file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The files git listed.
    pub listed: usize,
    /// The files among them a language claims.
    pub claimed: usize,
    /// How many of those each language claims, by its name, in the order
    /// the languages are offered files, one that claims none among them.
    pub by_language: Vec<(String, usize)>,
    /// Those whose stat said they were unchanged, so were not read.
    pub unchanged: usize,
    /// Those read whose content an earlier index had parsed.
    pub reused: usize,
    /// Those read and parsed.
    pub parsed: usize,
    /// Those not read, or read and not parsed.
    pub skipped: usize,
    /// The files lying over the commit among those indexed.
    pub overlaid: usize,
    /// The files listed that no language claims and that hold code of a
    /// kind Logos names, counted by kind, the most first.
    pub unread: Vec<Unread>,
    /// The files listed that a generator wrote from a schema, counted by
    /// the schema language, the most first: neither claimed nor unread, since
    /// their parts are the schema's.
    pub generated: Vec<Generated>,
}

/// Indexes the repository at `root`, which git listed as `listed`, into
/// `index`, each file in the language of `languages` that claims it, `now`
/// being the time in nanoseconds since the epoch.
///
/// The order `listed` names the files in changes nothing: the snapshot is
/// saved in path order and each store is kept by its content.
pub fn index(
    root: &Path,
    listed: &Listed,
    index: &mut Index,
    now: i64,
    languages: &Languages,
) -> Result<Report, IndexingError> {
    let reader = Root::open(root).map_err(|error| IndexingError::Root(error.kind()))?;
    let earlier = index.snapshot(root).map_err(IndexingError::Index)?;
    let manifests: Vec<PackageFile> = languages
        .read_manifests(&listed.paths, |path| {
            reader.read_text(path, MANIFEST_MOST).ok()
        })
        .into_iter()
        .map(|(path, package)| PackageFile { path, package })
        .collect();
    let around = surroundings(root, &manifests);
    let claimed: Vec<Claimed<'_>> = listed
        .paths
        .iter()
        .filter(|path| niobe_logos_syntax::generated::source(path).is_none())
        .filter_map(|path| {
            let language = languages.of(path)?;
            let place = language.place(path, &around);
            Some(Claimed {
                path,
                language,
                place,
            })
        })
        .collect();
    let mut report = Report {
        listed: listed.paths.len(),
        claimed: claimed.len(),
        by_language: languages
            .iter()
            .map(|language| {
                let count = claimed
                    .iter()
                    .filter(|file| file.language.parser() == language.parser())
                    .count();
                (language.name().to_owned(), count)
            })
            .collect(),
        ..Report::default()
    };
    let (unchanged, looked) = by_stat(root, &claimed, earlier.as_ref());
    report.unchanged = unchanged.len();
    let sizes: Vec<Option<u64>> = looked
        .iter()
        .map(|looked| looked.stat.map(|stat| stat.size))
        .collect();
    let mut parsing = Parsing::default();
    for batch in batches(&sizes, BATCH_TEXT) {
        let looked = looked.get(batch).unwrap_or_default();
        let read = parallel(looked, |looked| read(&reader, looked));
        parsing.take(index, read)?;
    }
    let outcome = parsing.outcome;
    refused(&mut report, &outcome.held);
    report.unread = unread(&listed.paths, languages, &outcome.held);
    report.generated = generated(&listed.paths);
    report.reused = outcome.reused;
    report.parsed = outcome.stores.len();
    report.skipped = outcome.skipped.len();
    let mut files: Vec<Indexed> = unchanged.into_iter().chain(outcome.files).collect();
    for file in &mut files {
        file.overlaid = listed.changed.binary_search(&file.path).is_ok();
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    report.overlaid = files.iter().filter(|file| file.overlaid).count();
    let mut skipped = outcome.skipped;
    skipped.sort_by(|a, b| a.path.cmp(&b.path));
    let snapshot = Snapshot {
        head: listed.head.clone(),
        taken: now,
        listed: listed.paths.len(),
        files,
        skipped,
        manifests,
        unread: Some(report.unread.clone()),
        generated: Some(report.generated.clone()),
        generated_files: generated_files(&reader, &listed.paths),
        aliases: crate::aliases::read(&listed.paths, |path| {
            reader.read_text(path, MANIFEST_MOST).ok()
        }),
    };
    index
        .save(root, &snapshot, &outcome.stores)
        .map_err(IndexingError::Index)?;
    Ok(report)
}

/// Takes the files `held` out of the language that claimed them, which
/// read none of them.
fn refused(report: &mut Report, held: &[Held]) {
    report.claimed = report.claimed.saturating_sub(held.len());
    for file in held {
        if let Some((_, files)) = report
            .by_language
            .iter_mut()
            .find(|(name, _)| *name == file.language)
        {
            *files = files.saturating_sub(1);
        }
    }
}

/// The files of `paths` no language of `languages` claims, and those
/// `held` holding another kind than the language that claimed them reads,
/// counted by the kind of code each holds where it is one Logos names, the
/// most first and kinds of as many files in the order of their names.
fn unread(paths: &[RepoPath], languages: &Languages, held: &[Held]) -> Vec<Unread> {
    let mut counted: BTreeMap<&'static str, usize> = BTreeMap::new();
    let kinds = paths
        .iter()
        .filter(|path| {
            languages.of(path).is_none() && niobe_logos_syntax::generated::source(path).is_none()
        })
        .filter_map(niobe_logos_syntax::unread::kind)
        .chain(held.iter().map(|file| file.kind));
    for kind in kinds {
        let files = counted.entry(kind).or_default();
        *files = files.saturating_add(1);
    }
    let mut unread: Vec<Unread> = counted
        .into_iter()
        .map(|(kind, files)| Unread {
            kind: kind.to_owned(),
            files,
        })
        .collect();
    unread.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.kind.cmp(&b.kind)));
    unread
}

/// Each file of `paths` a generator wrote from a schema, read through
/// `reader` no further than the largest file read, with the schema its
/// first comments name, in path order: one that cannot be read is left
/// out, since no compiler's reading of it can be checked against it.
fn generated_files(reader: &Root, paths: &[RepoPath]) -> Vec<GeneratedFile> {
    let most = u64::try_from(niobe_logos_syntax::LARGEST).unwrap_or(u64::MAX);
    let generated: Vec<&RepoPath> = paths
        .iter()
        .filter(|path| niobe_logos_syntax::generated::source(path).is_some())
        .collect();
    let mut files: Vec<GeneratedFile> = parallel(&generated, |path| {
        let bytes = reader.read(path, most).ok()?;
        let head = bytes
            .get(..niobe_logos_syntax::generated::HEAD)
            .unwrap_or(&bytes);
        let schema = niobe_logos_syntax::generated::schema_named(&String::from_utf8_lossy(head))
            .and_then(|written| RepoPath::new(written).ok());
        Some(GeneratedFile {
            path: (*path).clone(),
            content: Sha256::of(&bytes),
            schema,
        })
    })
    .into_iter()
    .flatten()
    .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// The files of `paths` a generator wrote from a schema, counted by the
/// schema language, the most first and languages of as many files in the
/// order of their names.
fn generated(paths: &[RepoPath]) -> Vec<Generated> {
    let mut counted: BTreeMap<&'static str, usize> = BTreeMap::new();
    for from in paths
        .iter()
        .filter_map(niobe_logos_syntax::generated::source)
    {
        let files = counted.entry(from).or_default();
        *files = files.saturating_add(1);
    }
    let mut generated: Vec<Generated> = counted
        .into_iter()
        .map(|(from, files)| Generated {
            from: from.to_owned(),
            files,
        })
        .collect();
    generated.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.from.cmp(&b.from)));
    generated
}

/// What the files of the repository at `root` are placed by: the root's
/// own name and `manifests`, the manifests listed with what each names.
#[must_use]
pub fn surroundings(root: &Path, manifests: &[PackageFile]) -> Surroundings {
    let mut around = Surroundings::new(crate::history::root_package(root));
    for manifest in manifests {
        around.add(&manifest.path, manifest.package.clone());
    }
    around
}

/// A file a language claims, and where it lies in that language, which
/// names its parts.
struct Claimed<'a> {
    path: &'a RepoPath,
    language: &'a dyn Language,
    place: Place,
}

/// A file a language claims that is to be read, with the stat it had
/// before it was read.
struct Looked<'a> {
    file: &'a Claimed<'a>,
    stat: Option<Stat>,
}

/// The files whose stat matches the earlier snapshot's, taken as they were,
/// and those to read, each with the stat it had before it is read, so that
/// a change while it is read shows as a stat that differs next time.
fn by_stat<'a>(
    root: &Path,
    claimed: &'a [Claimed<'a>],
    earlier: Option<&Snapshot>,
) -> (Vec<Indexed>, Vec<Looked<'a>>) {
    let before: BTreeMap<&RepoPath, &Indexed> = earlier
        .map(|snapshot| {
            snapshot
                .files
                .iter()
                .map(|file| (&file.path, file))
                .collect()
        })
        .unwrap_or_default();
    let trusted_before = earlier.map_or(i64::MIN, |snapshot| snapshot.taken.saturating_sub(GRACE));
    let mut unchanged = Vec::new();
    let mut looked = Vec::new();
    for file in claimed {
        let stat = stat(&root.join(file.path.as_str()));
        let same = before.get(file.path).filter(|before| {
            before.parser == file.language.parser()
                && before.place == file.place.key()
                && Some(before.stat) == stat
                && before.stat.modified < trusted_before
        });
        match same {
            Some(before) => unchanged.push((*before).clone()),
            None => looked.push(Looked { file, stat }),
        }
    }
    (unchanged, looked)
}

/// What the file at `at` looks like on disk, without following a link at
/// its end; `None` where it cannot be looked at, so it is read and the
/// reader says why.
fn stat(at: &Path) -> Option<Stat> {
    let found = fs::symlink_metadata(at).ok()?;
    let nanos =
        |seconds: i64, nanos: i64| seconds.saturating_mul(1_000_000_000).saturating_add(nanos);
    Some(Stat {
        size: found.size(),
        modified: nanos(found.mtime(), found.mtime_nsec()),
        changed: nanos(found.ctime(), found.ctime_nsec()),
        inode: found.ino(),
    })
}

/// The most text read for an index held at once: files are read and
/// parsed a batch at a time, so a repository of many large files takes no
/// more memory than this beside the facts kept.
const BATCH_TEXT: u64 = 256 * 1024 * 1024;

/// The runs of files, by their place in order, read and parsed together,
/// each holding no more than `most` bytes of the files' `sizes` but one
/// file larger than that alone. A size is counted as no more than the
/// largest file read, which is refused past it, and an unknown one as that
/// largest.
fn batches(sizes: &[Option<u64>], most: u64) -> Vec<Range<usize>> {
    let largest = u64::try_from(niobe_logos_syntax::LARGEST).unwrap_or(u64::MAX);
    let mut batches = Vec::new();
    let mut start = 0;
    let mut held = 0_u64;
    for (at, size) in sizes.iter().enumerate() {
        let size = size.map_or(largest, |size| size.min(largest));
        if at > start && held.saturating_add(size) > most {
            batches.push(start..at);
            start = at;
            held = 0;
        }
        held = held.saturating_add(size);
    }
    if start < sizes.len() {
        batches.push(start..sizes.len());
    }
    batches
}

/// A file read for this index, or why it was not.
enum Read<'a> {
    Text {
        file: &'a Claimed<'a>,
        stat: Option<Stat>,
        text: String,
        content: Sha256,
    },
    Skipped(Skipped),
}

fn read<'a>(reader: &Root, looked: &Looked<'a>) -> Read<'a> {
    let Looked { file, stat } = *looked;
    let most = u64::try_from(niobe_logos_syntax::LARGEST).unwrap_or(u64::MAX);
    match reader.read_text(file.path, most) {
        Ok(text) => Read::Text {
            file,
            stat,
            content: Sha256::of(text.as_bytes()),
            text,
        },
        Err(error) => Read::Skipped(Skipped {
            path: file.path.clone(),
            why: error.why().to_string(),
        }),
    }
}

/// A file read whose content no store holds yet in its language at its
/// place.
struct ToParse<'a> {
    file: &'a Claimed<'a>,
    stat: Option<Stat>,
    text: String,
    content: Sha256,
}

/// The files read, each with its store found or made.
#[derive(Default)]
struct Outcome {
    files: Vec<Indexed>,
    stores: Vec<Store>,
    skipped: Vec<Skipped>,
    held: Vec<Held>,
    reused: usize,
}

/// A file the language that claimed it found to hold another kind of code,
/// as a `.m` file of MATLAB is to Objective-C.
struct Held {
    /// The language that claimed it, by its name.
    language: String,
    /// The kind of code it holds.
    kind: &'static str,
}

/// The stores found and made so far, a batch of files read at a time.
#[derive(Default)]
struct Parsing<'a> {
    outcome: Outcome,
    /// Whether a store was kept already for each content, language and
    /// place looked up.
    kept: HashMap<(Sha256, &'a str, String), bool>,
    /// Each content, language and place a store was made for here.
    made: HashSet<(Sha256, &'a str, String)>,
}

impl<'a> Parsing<'a> {
    /// Finds the store of each file `read`, kept already, made for an
    /// earlier file or made by one parse per content, language and place,
    /// the parses run at once.
    fn take(&mut self, index: &Index, read: Vec<Read<'a>>) -> Result<(), IndexingError> {
        let mut to_parse: Vec<ToParse<'a>> = Vec::new();
        for read in read {
            match read {
                Read::Skipped(skipped) => self.outcome.skipped.push(skipped),
                Read::Text {
                    file,
                    stat,
                    text,
                    content,
                } => {
                    let key = (content, file.language.parser(), file.place.key());
                    if self.made.contains(&key) {
                        self.outcome.files.push(indexed(file, content, stat));
                    } else if self.is_kept(index, key)? {
                        self.outcome.reused = self.outcome.reused.saturating_add(1);
                        self.outcome.files.push(indexed(file, content, stat));
                    } else {
                        to_parse.push(ToParse {
                            file,
                            stat,
                            text,
                            content,
                        });
                    }
                }
            }
        }
        let parsed = parallel(&to_parse, |parse| {
            let file = parse.file;
            file.language
                .read(&parse.text, &file.place, Reading::Whole)
                .map(|items| FileItems::encode(&items))
        });
        for (parse, facts) in to_parse.into_iter().zip(parsed) {
            self.made_from(parse, facts);
        }
        Ok(())
    }

    /// Whether `index` keeps a store for `key`, asked once for each.
    fn is_kept(
        &mut self,
        index: &Index,
        key: (Sha256, &'a str, String),
    ) -> Result<bool, IndexingError> {
        if let Some(known) = self.kept.get(&key) {
            return Ok(*known);
        }
        let found = index
            .stored(&key.0, key.1, &key.2)
            .map_err(IndexingError::Index)?
            .is_some();
        self.kept.insert(key, found);
        Ok(found)
    }

    /// Keeps what parsing `parse` gave: its store, once for each content,
    /// language and place, or why it holds none.
    fn made_from(&mut self, parse: ToParse<'a>, facts: Result<Vec<u8>, SyntaxError>) {
        let ToParse {
            file,
            stat,
            content,
            ..
        } = parse;
        match facts {
            Ok(facts) => {
                let place = file.place.key();
                if self
                    .made
                    .insert((content, file.language.parser(), place.clone()))
                {
                    self.outcome.stores.push(Store {
                        content,
                        parser: file.language.parser().to_owned(),
                        place,
                        facts,
                    });
                }
                self.outcome.files.push(indexed(file, content, stat));
            }
            Err(SyntaxError::Holds(kind)) => self.outcome.held.push(Held {
                language: file.language.name().to_owned(),
                kind,
            }),
            Err(error) => self.outcome.skipped.push(Skipped {
                path: file.path.clone(),
                why: error.to_string(),
            }),
        }
    }
}

fn indexed(file: &Claimed<'_>, content: Sha256, stat: Option<Stat>) -> Indexed {
    Indexed {
        path: file.path.clone(),
        content,
        parser: file.language.parser().to_owned(),
        place: file.place.key(),
        // A file that could not be looked at but read is kept with a stat no
        // file has, so it is read again next time.
        stat: stat.unwrap_or(Stat {
            size: u64::MAX,
            modified: i64::MAX,
            changed: i64::MAX,
            inode: u64::MAX,
        }),
        overlaid: false,
    }
}

/// `work` applied to each of `items` on as many threads as the machine has
/// processors, the results in the order of `items`. Where no thread can be
/// started the work is done on this one.
pub(crate) fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(items.len());
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    let drain = || {
        let mut mine = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else {
                break;
            };
            mine.push((at, work(item)));
        }
        if let Ok(mut done) = done.lock() {
            done.extend(mine);
        }
    };
    thread::scope(|scope| {
        for _ in 1..workers {
            // A thread that cannot be started leaves its share to the others.
            let _ = thread::Builder::new().spawn_scoped(scope, drain);
        }
        drain();
    });
    let mut done = done
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

/// Why a repository could not be indexed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexingError {
    /// Git could not say what the repository holds.
    Git(GitError),
    /// The folder, which is in no repository, was not walked.
    Folder(FolderError),
    /// The repository's root could not be opened.
    Root(std::io::ErrorKind),
    /// The index could not be read or saved.
    Index(IndexError),
}

impl fmt::Display for IndexingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git(error) => error.fmt(f),
            Self::Folder(error) => error.fmt(f),
            Self::Root(kind) => write!(f, "the repository's root could not be opened: {kind}"),
            Self::Index(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for IndexingError {}

#[cfg(test)]
mod tests {
    use super::batches;

    fn covered(batches: &[std::ops::Range<usize>], files: usize) -> Vec<usize> {
        batches
            .iter()
            .flat_map(Clone::clone)
            .take(files + 1)
            .collect()
    }

    #[test]
    fn files_are_read_in_batches_of_at_most_the_text_held_at_once_in_their_order() {
        let sizes = [Some(40), Some(30), Some(30), Some(50), Some(10)];
        let batches = batches(&sizes, 100);
        assert_eq!(batches, vec![0..3, 3..5]);
        assert_eq!(covered(&batches, sizes.len()), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_file_larger_than_a_batch_is_read_alone() {
        let batches = batches(&[Some(10), Some(500), Some(10)], 100);
        assert_eq!(batches, vec![0..1, 1..2, 2..3]);
    }

    #[test]
    fn a_file_whose_size_is_not_known_is_counted_as_the_largest_read() {
        let largest = u64::try_from(niobe_logos_syntax::LARGEST).unwrap_or(u64::MAX);
        let batches = batches(&[Some(1), None, Some(1)], largest);
        assert_eq!(batches, vec![0..1, 1..2, 2..3]);
    }

    #[test]
    fn a_file_counts_no_more_than_the_largest_read() {
        let largest = u64::try_from(niobe_logos_syntax::LARGEST).unwrap_or(u64::MAX);
        let batches = batches(&[Some(u64::MAX), Some(u64::MAX)], largest * 2);
        assert_eq!(batches, vec![0..2]);
    }

    #[test]
    fn no_files_make_no_batches() {
        assert!(batches(&[], 100).is_empty());
    }
}
