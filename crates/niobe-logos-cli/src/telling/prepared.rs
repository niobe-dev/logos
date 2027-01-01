// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The decisions standing in a repository, prepared so that a call about
//! to open a file is answered without git, the index or the graph: one file
//! under the cache for each repository, its first line saying where each
//! decision lies and its others a decision each, so that a call parses the
//! few on what it opens however many there are.
//!
//! It is a cache of what the records and the code said as it was written,
//! and holds what each was read from, so that a reader tells what moved
//! since: the names of the records — a record's name is the hash of its
//! bytes, so the names say everything — and the content of each file a
//! decision is on. Removing it loses nothing: the next prompt writes it
//! again.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::ops::Range;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use niobe_logos_cli::anchoring::OnDisk;
use niobe_logos_cli::freshness::{self, Now};
use niobe_logos_cli::{graph, store};
use niobe_logos_core::node::Tree;
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_core::{Anchor, Freshness, HeldBy, NodeId, Part, RepoPath, Sha256, Symbol};
use niobe_logos_records::{FILE as RECORD_MOST, Read, read_named};
use niobe_logos_repo::{Links, Root, Unwritable, open_regular};
use niobe_logos_syntax::{FileItems, Languages, Place as Lying, Reading};
use serde::{Deserialize, Serialize};

use super::{at, told};
use crate::claims::Sources;
use crate::deciding::{self, Listed, gathered, on_disk, private_records, shared_dir};
use crate::origin::{Origin, Whose as By};
use crate::{Failure, Place, failed, index_syntax};

/// The name of the file the decisions are prepared in.
pub(super) const FILE: &str = "prepared";

/// The shape of that file: one of another is read as none at all.
const FORMAT: u32 = 1;

/// The most read of it.
const MOST: u64 = 64 * 1024 * 1024;

/// The most the decisions themselves take in it, under [`MOST`] by more
/// than the line saying where each lies ever takes.
const DECISIONS_MOST: usize = 32 * 1024 * 1024;

/// The most decisions prepared that may be someone else's: a call reads
/// what is prepared whole, and a clone brings as many as its author likes.
const FOREIGN_MOST: usize = 2_000;

/// The most of a file read to tell whether it is the one prepared from,
/// and of all a call opens together.
const READ_MOST: u64 = 1024 * 1024;
const READ_TOGETHER_MOST: u64 = 4 * READ_MOST;

/// The most parsed again, of every file a call opens that changed since, to
/// compare the parts in them: a call waits, and parsing is most of what it
/// waits on.
const COMPARED_MOST: usize = 32 * 1024;

/// The most records not prepared yet that are read for what they
/// supersede or withdraw; past it no decision is said to stand until the
/// next prompt prepares them.
const NEW_MOST: usize = 64;

/// The most files a part no longer found is said to have been in; of more,
/// it is said of the folder holding them all.
const LAST_KNOWN_MOST: usize = 8;

/// How long a file another `logos` staged is left: one still there was
/// stopped before it put it in place.
const STAGED_KEPT: Duration = Duration::from_secs(60 * 60);

/// The most bytes of what was decided, and of a rule, as they are written.
const TEXT_MOST: usize = 600;

/// The most bytes of a part's name, and of what holds a rule.
const NAME_MOST: usize = 240;

/// The directory holding one for each repository decisions are prepared
/// for.
pub(super) fn repositories(cache: &Path) -> PathBuf {
    cache.join("hook")
}

/// The directory what is prepared for the repository at `root` is kept in,
/// named by the hash of the root's path.
pub(super) fn directory(cache: &Path, root: &Path) -> PathBuf {
    let hash = Sha256::of(root.as_os_str().as_encoded_bytes()).to_string();
    repositories(cache).join(hash.strip_prefix(Sha256::PREFIX).unwrap_or(&hash))
}

/// Takes away what a `logos` stopped as it prepared left in `directory`, as
/// far as it can.
pub(super) fn clear_out(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let staged = format!("{FILE}.");
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&staged)
            && told::older(&entry, STAGED_KEPT)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Where each decision lies, and what they were read from.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Header {
    format: u32,
    /// The name of every record in the repository.
    shared: BTreeSet<String>,
    /// The name of every record kept on this machine alone.
    private: BTreeSet<String>,
    /// Each file a decision is on a part of, as it was read.
    files: BTreeMap<String, FileRead>,
    /// The decisions on each file's parts, on the file and on each folder,
    /// the root written empty, by their lines after this one.
    places: BTreeMap<String, Vec<usize>>,
    /// How many decisions were not prepared, each perhaps someone else's:
    /// there were too many.
    not_prepared: usize,
}

/// A file as it was read: its content, and where its parts are named from,
/// so that the file as it is later is read into the same names.
#[derive(Debug, Serialize, Deserialize)]
struct FileRead {
    content: String,
    package: String,
    module: Vec<String>,
}

/// One decision that stands.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    /// Its record's name.
    pub(super) record: String,
    pub(super) whose: Whose,
    pub(super) quoted: Quoted,
    pub(super) parts: Vec<On>,
}

/// What a record says, in its writer's words.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Quoted {
    what: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    held_by: Option<String>,
}

/// A part a decision is on, where it stood as this was prepared.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct On {
    /// The part's name.
    pub(super) part: String,
    /// The file holding it, or the folder it is.
    pub(super) path: String,
    /// The part's symbol, whole; none for a file or a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    symbol: Option<String>,
    held: Held,
    code: Code,
}

/// What a part is held by, as a decision holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Held {
    Item {
        signature: String,
        body: Option<String>,
    },
    Surface(String),
    Path,
}

impl From<&Part> for Held {
    fn from(part: &Part) -> Self {
        match part {
            Part::Item { signature, body } => Self::Item {
                signature: signature.to_string(),
                body: body.as_ref().map(ToString::to_string),
            },
            Part::Surface(surface) => Self::Surface(surface.to_string()),
            Part::Path => Self::Path,
        }
    }
}

/// How a part reads against the decision on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Code {
    AsDecided,
    ChangedSince,
    /// No part of the code carries its name any more, and not exactly one
    /// other reads as it did.
    NotFound,
    /// Nothing here says whether it changed: its file did, or is too large
    /// to tell while a call waits, and was not compared, or is one Logos
    /// reads no parts of, which a decision holds by its path alone.
    NotCompared,
}

/// Whose a record is. Whether it is committed is left out, since a commit
/// made after this was prepared would leave it wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Whose {
    /// Committed under the user's email, or kept on this machine alone.
    User,
    /// Recorded in this checkout, no commit having brought it.
    RecordedHere,
    SomeoneElse,
    NotKnown,
}

impl Whose {
    /// Whether the record may be someone else's.
    pub(super) const fn foreign(self) -> bool {
        match self {
            Self::User | Self::RecordedHere => false,
            Self::SomeoneElse | Self::NotKnown => true,
        }
    }
}

impl From<&Origin> for Whose {
    fn from(origin: &Origin) -> Self {
        match origin {
            Origin::Private => Self::User,
            Origin::Uncommitted => Self::RecordedHere,
            Origin::Unsaid => Self::NotKnown,
            Origin::Committed { whose, .. } => match whose {
                By::You => Self::User,
                By::SomeoneElse => Self::SomeoneElse,
                By::NotKnown => Self::NotKnown,
            },
        }
    }
}

/// Prepares the decisions standing in the repository at `place`, and says
/// how many there are; its code is read only where there are any.
pub(super) fn prepare(place: &mut Place) -> Result<usize, Failure> {
    // Listed before they are read: one that arrives between the two is
    // then one not prepared yet, rather than one never looked at.
    let mut header = Header {
        format: FORMAT,
        shared: shared_names(&place.root)?,
        private: private_names(&place.root)?,
        ..Header::default()
    };
    let root = Root::open(&place.root).map_err(failed)?;
    let shared = store::read_all(&root, &shared_dir()).map_err(failed)?;
    let private = private_records(&place.root)?;
    let (mut lines, mut foreign, mut size) = (Vec::new(), 0_usize, 0_usize);
    if !(shared.decisions.is_empty() && private.decisions.is_empty()) {
        index_syntax(place, Instant::now())?;
        let loaded = graph::load(&place.index, &place.root)
            .map_err(failed)?
            .ok_or_else(|| failed("the repository is not indexed"))?;
        let graph = loaded.graph(&place.languages).map_err(failed)?;
        let tree = graph.tree();
        let origins = deciding::origins(place.git.as_ref(), &place.root, &shared)?;
        let now = Now::new(loaded.files());
        let stand = |anchor: &Anchor| {
            anchor.freshness(&now.seen(anchor, |path| on_disk(&place.root, path)))
        };
        let kept = Sources {
            shared: &shared,
            private: &private,
            origins: &origins,
        };
        let level = NodeId::Path(RepoPath::root());
        let directory = directory(&place.cache, &place.root);
        let last_known = LastKnown::new(loaded.files(), &directory);
        // The user's own first, so that what is left out is others'.
        for one in gathered(tree, &level, &kept, &stand).shown {
            let theirs = one.origin.foreign();
            if theirs && foreign == FOREIGN_MOST {
                header.not_prepared = header.not_prepared.saturating_add(1);
                continue;
            }
            let parts = placed(tree, &last_known, &one, &stand, &|path| {
                on_disk(&place.root, path)
            });
            let line = serde_json::to_string(&entry(&one, parts.clone())).map_err(failed)?;
            size = size.saturating_add(line.len());
            if size > DECISIONS_MOST {
                header.not_prepared = header.not_prepared.saturating_add(1);
                continue;
            }
            foreign = foreign.saturating_add(usize::from(theirs));
            let paths: BTreeSet<&String> = parts.iter().map(|part| &part.path).collect();
            for path in paths {
                header
                    .places
                    .entry(path.clone())
                    .or_default()
                    .push(lines.len());
            }
            lines.push(line);
        }
        // From what the parts were read from, never read again: a file
        // saved meanwhile is then one that changed since.
        header.files = files_read(&loaded, &header.places);
    }
    write(&directory(&place.cache, &place.root), &header, &lines)?;
    Ok(lines.len())
}

/// Prepares them again where a hook is in use here, as Logos changes a
/// record: what fails is left for the next prompt, and the record changed
/// is told from what was prepared meanwhile by its name.
pub(crate) fn again(place: &mut Place) {
    if directory(&place.cache, &place.root).join(FILE).is_file() {
        let _ = prepare(place);
    }
}

/// The parts `one` is on, where each stands now: a part the code no longer
/// holds on the file it was last known in, as the code that took its place
/// is there, and on none where that is not known.
fn placed(
    tree: &Tree,
    last_known: &LastKnown<'_>,
    one: &Listed<'_>,
    stand: &deciding::Stand<'_>,
    on_disk: &dyn Fn(&RepoPath) -> OnDisk,
) -> Vec<On> {
    let anchors = deciding::anchors(one.recorded);
    if anchors.is_empty() {
        return vec![On {
            part: "the whole repository".to_owned(),
            path: String::new(),
            symbol: None,
            held: Held::Path,
            code: Code::AsDecided,
        }];
    }
    let mut parts = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        let (node, code) = match stand(anchor) {
            Freshness::Fresh => (anchor.node().clone(), held_now(anchor, on_disk)),
            Freshness::Moved(node) => (node, Code::AsDecided),
            Freshness::SignatureChanged | Freshness::BodyChanged => {
                (anchor.node().clone(), Code::ChangedSince)
            }
            Freshness::Unread => (anchor.node().clone(), Code::NotCompared),
            Freshness::Gone => (anchor.node().clone(), Code::NotFound),
            Freshness::Ambiguous(nodes) => {
                let paths = nodes
                    .iter()
                    .filter_map(|node| path_of(tree, node))
                    .collect();
                parts.extend(
                    few(paths)
                        .into_iter()
                        .map(|path| on(anchor.node(), path, anchor, Code::NotFound)),
                );
                continue;
            }
        };
        let paths = match path_of(tree, &node) {
            Some(path) => vec![path],
            None => match &node {
                NodeId::Path(path) => vec![path.as_str().to_owned()],
                NodeId::Symbol(symbol) => last_known.of(one.name, symbol),
            },
        };
        parts.extend(paths.into_iter().map(|path| on(&node, path, anchor, code)));
    }
    parts
}

/// How a part that is where it was reads: a file held by its path alone may
/// have been rewritten whole.
fn held_now(anchor: &Anchor, on_disk: &dyn Fn(&RepoPath) -> OnDisk) -> Code {
    match (anchor.part(), anchor.node()) {
        (Part::Path, NodeId::Path(path)) => match on_disk(path) {
            OnDisk::File => Code::NotCompared,
            OnDisk::Folder | OnDisk::Nothing => Code::AsDecided,
        },
        (Part::Path | Part::Surface(_) | Part::Item { .. }, _) => Code::AsDecided,
    }
}

fn on(node: &NodeId, path: String, anchor: &Anchor, code: Code) -> On {
    On {
        part: fitting(&node.to_string(), NAME_MOST),
        path,
        symbol: match node {
            NodeId::Symbol(symbol) => Some(symbol.to_string()),
            NodeId::Path(_) => None,
        },
        held: Held::from(anchor.part()),
        code,
    }
}

/// `paths`, or the folder holding them all where they are more than
/// [`LAST_KNOWN_MOST`].
fn few(paths: BTreeSet<String>) -> Vec<String> {
    if paths.len() <= LAST_KNOWN_MOST {
        return paths.into_iter().collect();
    }
    // In order, the first and the last differ as early as any two do.
    let (Some(first), Some(last)) = (paths.first(), paths.last()) else {
        return Vec::new();
    };
    let shared: Vec<&str> = folders(first)
        .zip(folders(last))
        .take_while(|(one, other)| one == other)
        .map(|(one, _)| one)
        .collect();
    vec![shared.join("/")]
}

/// The name of each folder on the way to the file at `path`.
fn folders(path: &str) -> impl Iterator<Item = &str> {
    path.rsplit_once('/')
        .map(|(folders, _)| folders.split('/'))
        .into_iter()
        .flatten()
}

/// The package of every file of a language that names its parts by no
/// package: such a file says nothing of where another's part was.
const NO_PACKAGE: &str = ".";

/// Where a part found nowhere any more was: the files it was prepared on
/// while it was there, and which files hold the modules of each package.
struct LastKnown<'a> {
    packages: BTreeMap<&'a str, Vec<(&'a [String], &'a RepoPath)>>,
    directory: &'a Path,
    before: OnceCell<BTreeMap<(String, String), BTreeSet<String>>>,
}

impl<'a> LastKnown<'a> {
    fn new(
        files: impl Iterator<Item = (&'a RepoPath, &'a FileItems)>,
        directory: &'a Path,
    ) -> Self {
        let mut packages: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for (path, items) in files {
            packages
                .entry(items.package())
                .or_default()
                .push((items.module(), path));
        }
        Self {
            packages,
            directory,
            before: OnceCell::new(),
        }
    }

    /// Where the part `symbol`, which `record` is about, was: where it was
    /// prepared on before, and otherwise the files of the deepest module on
    /// the way to it that there still is.
    fn of(&self, record: &str, symbol: &Symbol) -> Vec<String> {
        let before = self.before.get_or_init(|| placed_before(self.directory));
        match before.get(&(record.to_owned(), symbol.to_string())) {
            Some(paths) => few(paths.clone()),
            None => few(self.holding_module(symbol)),
        }
    }

    fn holding_module(&self, symbol: &Symbol) -> BTreeSet<String> {
        if symbol.package() == NO_PACKAGE {
            return BTreeSet::new();
        }
        let names: Vec<&str> = symbol
            .descriptors()
            .iter()
            .map(|descriptor| descriptor.name().as_str())
            .collect();
        let mut deepest = 0;
        let mut held = BTreeSet::new();
        for (module, path) in self.packages.get(symbol.package()).into_iter().flatten() {
            let on_the_way = module.len() <= names.len()
                && module.iter().zip(&names).all(|(one, name)| one == name);
            if !on_the_way || module.len() < deepest {
                continue;
            }
            if module.len() > deepest {
                deepest = module.len();
                held.clear();
            }
            held.insert(path.as_str().to_owned());
        }
        held
    }
}

/// The paths each record's parts were prepared on in `directory`, by the
/// record and the part's symbol; none where nothing is prepared there.
fn placed_before(directory: &Path) -> BTreeMap<(String, String), BTreeSet<String>> {
    let Ok(Some(prepared)) = Prepared::read(directory) else {
        return BTreeMap::new();
    };
    let mut paths: BTreeMap<_, BTreeSet<String>> = BTreeMap::new();
    for line in 0..prepared.lines.len().saturating_sub(1) {
        let Ok(entry) = prepared.entry(line) else {
            continue;
        };
        for part in entry.parts {
            if let Some(symbol) = part.symbol {
                paths
                    .entry((entry.record.clone(), symbol))
                    .or_default()
                    .insert(part.path);
            }
        }
    }
    paths
}

/// The path of the file holding `node`, or of the file or folder it is.
fn path_of(tree: &Tree, node: &NodeId) -> Option<String> {
    let mut at = node.clone();
    loop {
        if let NodeId::Path(path) = &at {
            return Some(match path.is_root() {
                true => String::new(),
                false => path.as_str().to_owned(),
            });
        }
        at = tree.get(&at)?.parent()?.clone();
    }
}

fn entry(one: &Listed<'_>, parts: Vec<On>) -> Entry {
    let decision = one.recorded.decision();
    let rule = decision.rule();
    Entry {
        record: one.name.to_owned(),
        whose: Whose::from(&one.origin),
        quoted: Quoted {
            what: fitting(decision.what().as_str(), TEXT_MOST),
            rule: rule.map(|rule| fitting(rule.text().as_str(), TEXT_MOST)),
            held_by: rule.and_then(|rule| match rule.held_by() {
                HeldBy::Nothing => None,
                HeldBy::Test(test) => {
                    Some(fitting(&format!("the test {}", test.as_str()), NAME_MOST))
                }
                HeldBy::Proof(path) => {
                    Some(fitting(&format!("the proof {}", path.as_str()), NAME_MOST))
                }
            }),
        },
        parts,
    }
}

/// `text` shown as marks where it would act or mislead, cut so that it is
/// at most `most` bytes as the answer writes it.
fn fitting(text: &str, most: usize) -> String {
    let shown = defuse(text, Shape::Lines, most);
    let mut taken = 0_usize;
    for (at, character) in shown.char_indices() {
        let written = match character {
            '<' => "\\u003c".len(),
            '"' | '\\' | '\n' | '\t' => 2,
            other => other.len_utf8(),
        };
        taken = taken.saturating_add(written);
        if taken > most {
            let end = shown.floor_char_boundary(at.saturating_sub('…'.len_utf8()));
            return format!("{}…", &shown[..end]);
        }
    }
    shown
}

/// What `loaded` read of each file of `places`.
fn files_read(
    loaded: &graph::Loaded,
    places: &BTreeMap<String, Vec<usize>>,
) -> BTreeMap<String, FileRead> {
    let read: BTreeMap<&RepoPath, &FileItems> = loaded
        .files()
        .filter(|(path, _)| places.contains_key(path.as_str()))
        .collect();
    loaded
        .snapshot()
        .files
        .iter()
        .filter_map(|file| {
            let items = read.get(&file.path)?;
            let read = FileRead {
                content: file.content.to_string(),
                package: items.package().to_owned(),
                module: items.module().to_vec(),
            };
            Some((file.path.as_str().to_owned(), read))
        })
        .collect()
}

/// Writes what was prepared under `directory`, readable by the user alone
/// since it holds their private records, through a file renamed into
/// place.
fn write(directory: &Path, header: &Header, lines: &[String]) -> Result<(), Failure> {
    let mut text = serde_json::to_string(header).map_err(failed)?;
    text.push('\n');
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
        .map_err(failed)?;
    let staged = directory.join(format!("{FILE}.{}", std::process::id()));
    let _ = fs::remove_file(&staged);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .and_then(|()| fs::rename(&staged, directory.join(FILE)))
        .map_err(|error| {
            let _ = fs::remove_file(&staged);
            failed(format!("{}: {error}", at(directory)))
        })
}

/// The names of the records in the repository at `root`; none where it has
/// none.
fn shared_names(root: &Path) -> Result<BTreeSet<String>, Failure> {
    names(root, &shared_dir())
}

/// The names of the records kept on this machine alone for `root`.
fn private_names(root: &Path) -> Result<BTreeSet<String>, Failure> {
    match store::data_of_this_process() {
        Ok(data) if data.is_dir() => names(&data, &store::private(root)),
        Ok(_) | Err(_) => Ok(BTreeSet::new()),
    }
}

fn names(root: &Path, dir: &RepoPath) -> Result<BTreeSet<String>, Failure> {
    let listed = match Root::open(root)
        .map_err(failed)?
        .list_first(dir, store::MOST)
    {
        Ok(listed) => listed,
        Err(error) if matches!(error.why(), Unwritable::Missing { .. }) => {
            return Ok(BTreeSet::new());
        }
        Err(error) => return Err(failed(error)),
    };
    Ok(listed
        .names()
        .iter()
        .filter(|name| store::is_record_name(name))
        .cloned()
        .collect())
}

/// What was prepared, read back.
pub(super) struct Prepared {
    header: Header,
    text: String,
    lines: Vec<Range<usize>>,
}

impl Prepared {
    /// What is prepared under `directory`; none where nothing is, or where
    /// another version of Logos wrote it.
    pub(super) fn read(directory: &Path) -> Result<Option<Self>, Failure> {
        let unreadable = |why: String| {
            failed(format!(
                "the decisions prepared in {}: {why}",
                at(directory)
            ))
        };
        let file = match open_regular(&directory.join(FILE), Links::Refused) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(unreadable(error.to_string())),
        };
        let mut text = String::new();
        file.take(MOST)
            .read_to_string(&mut text)
            .map_err(|error| unreadable(error.to_string()))?;
        let mut lines = Vec::new();
        let mut from = 0;
        for line in text.split_inclusive('\n') {
            let to = from + line.len();
            lines.push(from..to);
            from = to;
        }
        let first = text.lines().next().unwrap_or_default();
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let Format { format } =
            serde_json::from_str(first).map_err(|why| unreadable(why.to_string()))?;
        if format != FORMAT {
            return Ok(None);
        }
        let header = serde_json::from_str(first).map_err(|why| unreadable(why.to_string()))?;
        Ok(Some(Self {
            header,
            text,
            lines,
        }))
    }

    /// The lines of the decisions on `path` or a part in it, and on none of
    /// what holds it.
    pub(super) fn on(&self, path: &str) -> &[usize] {
        self.header.places.get(path).map_or(&[], Vec::as_slice)
    }

    /// The decision on `line`.
    pub(super) fn entry(&self, line: usize) -> Result<Entry, Failure> {
        let missing = || failed("the decisions prepared end before one they name");
        let range = self
            .lines
            .get(line.saturating_add(1))
            .ok_or_else(missing)?
            .clone();
        serde_json::from_str(self.text.get(range).ok_or_else(missing)?)
            .map_err(|why| failed(format!("a decision prepared is not read: {why}")))
    }

    /// How many decisions, each perhaps someone else's, were not prepared.
    pub(super) const fn not_prepared(&self) -> usize {
        self.header.not_prepared
    }

    /// The one file with a decision on it whose path is `written` or ends
    /// with it; none where several do.
    pub(super) fn only_file(&self, written: &str) -> Option<String> {
        let mut ending = self.header.files.keys().filter(|path| {
            path.strip_suffix(written)
                .is_some_and(|before| before.is_empty() || before.ends_with('/'))
        });
        match (ending.next(), ending.next()) {
            (Some(one), None) => Some(one.clone()),
            _ => None,
        }
    }

    /// Which of the decisions prepared still stand by the records as they
    /// are in the repository at `root` now.
    pub(super) fn standing(&self, root: &Path) -> Result<Standing, Failure> {
        let (shared, private) = (shared_names(root)?, private_names(root)?);
        let new = |now: &BTreeSet<String>, then: &BTreeSet<String>| -> Vec<String> {
            now.difference(then).cloned().collect()
        };
        let (new_shared, new_private) = (
            new(&shared, &self.header.shared),
            new(&private, &self.header.private),
        );
        let arrived = new_shared.len().saturating_add(new_private.len());
        if arrived > NEW_MOST {
            return Ok(Standing::NotKnown);
        }
        let mut no_longer: BTreeSet<String> = self
            .header
            .shared
            .union(&self.header.private)
            .filter(|name| !shared.contains(*name) && !private.contains(*name))
            .cloned()
            .collect();
        let Some(named) = named_by(root, &shared_dir(), &new_shared) else {
            return Ok(Standing::NotKnown);
        };
        no_longer.extend(named);
        if !new_private.is_empty() {
            let data = store::data_of_this_process().map_err(failed)?;
            let Some(named) = named_by(&data, &store::private(root), &new_private) else {
                return Ok(Standing::NotKnown);
            };
            no_longer.extend(named);
        }
        Ok(Standing::But(no_longer))
    }
}

/// The records those `names` name supersede or withdraw, whoever wrote
/// them: a claim not weighed yet is enough not to hand a decision over as
/// one that stands, and the next prompt weighs it. `None` where one of them
/// is not read, as one a newer Logos wrote is not, since what it takes back
/// is then not known.
fn named_by(root: &Path, dir: &RepoPath, names: &[String]) -> Option<Vec<String>> {
    if names.is_empty() {
        return Some(Vec::new());
    }
    let opened = Root::open(root).ok()?;
    let most = u64::try_from(RECORD_MOST).unwrap_or(u64::MAX);
    let mut named = Vec::new();
    for name in names {
        let bytes = opened.read(&dir.child(name).ok()?, most).ok()?;
        let hash = match read_named(name, &bytes).ok()? {
            Read::Decision(recorded) => recorded.decision().supersedes().copied(),
            Read::Withdrawal(taken) => Some(*taken.withdraws()),
            Read::OtherKind { .. } => None,
            Read::Newer { .. } => return None,
        };
        named.extend(hash.map(|hash| niobe_logos_records::name_of(&hash)));
    }
    Some(named)
}

/// Which decisions prepared are still said.
pub(super) enum Standing {
    /// All but these records.
    But(BTreeSet<String>),
    /// Not known: more records arrived since than are read for what they
    /// supersede while a call waits, or one that is not read.
    NotKnown,
}

/// What a file holds now, against what it held as this was prepared.
enum Seen {
    AsPrepared,
    /// It changed: what it is held by now, and each part in it.
    Now {
        surface: Held,
        parts: BTreeMap<String, Held>,
        /// How many parts are held by each.
        alike: BTreeMap<Held, usize>,
    },
    NotRead,
}

/// How the parts decisions are on read now, each file looked at once, and
/// no more of them together than a call may wait on.
pub(super) struct Codes<'a> {
    root: Option<Root>,
    languages: Languages,
    files: Option<&'a BTreeMap<String, FileRead>>,
    seen: RefCell<BTreeMap<String, Seen>>,
    read_left: Cell<u64>,
    compared_left: Cell<usize>,
}

impl<'a> Codes<'a> {
    pub(super) fn new(root: &Path, prepared: &'a Prepared) -> Self {
        Self {
            root: Root::open(root).ok(),
            languages: Languages::built_in(),
            files: Some(&prepared.header.files),
            seen: RefCell::default(),
            read_left: Cell::new(READ_TOGETHER_MOST),
            compared_left: Cell::new(COMPARED_MOST),
        }
    }

    /// How `parts` read now, taken together: changed where one did.
    pub(super) fn of(&self, parts: &[&On]) -> Code {
        let codes: Vec<Code> = parts.iter().map(|part| self.one(part)).collect();
        [Code::ChangedSince, Code::NotFound, Code::NotCompared]
            .into_iter()
            .find(|code| codes.contains(code))
            .unwrap_or(Code::AsDecided)
    }

    /// How `part` reads in its file: by its name first, so that a part that
    /// changed is not taken for another that reads as it did, and by what
    /// it holds only where its name is gone.
    fn one(&self, part: &On) -> Code {
        let was = || self.files.and_then(|files| files.get(&part.path));
        // A folder, or a file that was not there or not read, holds nothing
        // to compare.
        if part.held == Held::Path || (part.code == Code::NotFound && was().is_none()) {
            return part.code;
        }
        let mut seen = self.seen.borrow_mut();
        let seen = seen
            .entry(part.path.clone())
            .or_insert_with(|| self.look(&part.path).unwrap_or(Seen::NotRead));
        let (surface, parts, alike) = match seen {
            Seen::AsPrepared => return part.code,
            Seen::NotRead => return Code::NotCompared,
            Seen::Now {
                surface,
                parts,
                alike,
            } => (surface, parts, alike),
        };
        let now = match &part.symbol {
            None => Some(&*surface),
            Some(symbol) => parts.get(symbol),
        };
        match now {
            Some(now) if *now == part.held => Code::AsDecided,
            Some(_) => Code::ChangedSince,
            None if part.code == Code::NotFound => Code::NotFound,
            None => match alike.get(&part.held) {
                Some(1) => Code::AsDecided,
                Some(_) | None => Code::NotFound,
            },
        }
    }

    /// The file at `path` as it is; none where it is not read or not
    /// compared.
    fn look(&self, path: &str) -> Option<Seen> {
        let was = self.files?.get(path)?;
        let path = RepoPath::new(path).ok()?;
        let most = READ_MOST.min(self.read_left.get());
        let text = self.root.as_ref()?.read_text(&path, most).ok()?;
        let length = u64::try_from(text.len()).unwrap_or(u64::MAX);
        self.read_left
            .set(self.read_left.get().saturating_sub(length));
        if was.content == Sha256::of(text.as_bytes()).to_string() {
            return Some(Seen::AsPrepared);
        }
        self.compared_left
            .set(self.compared_left.get().checked_sub(text.len())?);
        let module: Vec<&str> = was.module.iter().map(String::as_str).collect();
        let file = self
            .languages
            .of(&path)?
            .read(&text, &Lying::new(&was.package, &module), Reading::Parts)
            .ok()?;
        let mut parts = BTreeMap::new();
        for item in file.items() {
            // The first of a name written twice, as the index keeps it.
            parts
                .entry(item.symbol().to_string())
                .or_insert_with(|| Held::from(&freshness::held(item)));
        }
        let mut alike: BTreeMap<Held, usize> = BTreeMap::new();
        for held in parts.values() {
            let count = alike.entry(held.clone()).or_default();
            *count = count.saturating_add(1);
        }
        Some(Seen::Now {
            surface: Held::Surface(file.surface().to_string()),
            parts,
            alike,
        })
    }
}

#[cfg(test)]
impl Codes<'_> {
    pub(super) fn none() -> Self {
        Self {
            root: None,
            languages: Languages::built_in(),
            files: None,
            seen: RefCell::default(),
            read_left: Cell::new(0),
            compared_left: Cell::new(0),
        }
    }
}

/// An entry as long as one is ever written, each text made by `long`.
#[cfg(test)]
pub(super) fn longest(long: &dyn Fn(usize) -> String) -> Entry {
    let on = On {
        part: fitting(&long(NAME_MOST * 2), NAME_MOST),
        path: String::new(),
        symbol: None,
        held: Held::Path,
        code: Code::ChangedSince,
    };
    Entry {
        record: "a".repeat(67),
        whose: Whose::RecordedHere,
        quoted: Quoted {
            what: fitting(&long(TEXT_MOST * 2), TEXT_MOST),
            rule: Some(fitting(&long(TEXT_MOST * 2), TEXT_MOST)),
            held_by: Some(fitting(&long(NAME_MOST * 2), NAME_MOST)),
        },
        parts: vec![on; super::PARTS_SHOWN + 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_last_known_in_many_files_is_said_of_the_folder_holding_them_all() {
        let paths = |folder: &str, count: usize| -> BTreeSet<String> {
            (0..count).map(|at| format!("{folder}/{at}.go")).collect()
        };
        assert_eq!(few(paths("a", 2)), ["a/0.go", "a/1.go"]);
        assert_eq!(few(paths("a/b", 9)), ["a/b"]);
        let mut apart = paths("a/b", 9);
        apart.extend(paths("a/bc", 1));
        assert_eq!(few(apart.clone()), ["a"]);
        apart.insert("z.go".to_owned());
        assert_eq!(few(apart), [""]);
        assert_eq!(few(BTreeSet::new()), [""; 0]);
    }

    #[test]
    fn a_text_is_cut_to_the_bytes_it_takes_as_it_is_written_and_says_so() {
        assert_eq!(fitting("short", 10), "short");
        for text in ["<".repeat(50), "字".repeat(50), "\"\\\n".repeat(50)] {
            let cut = fitting(&text, 60);
            let written = serde_json::to_string(&cut)
                .expect("text is JSON")
                .replace('<', "\\u003c");
            assert!(
                written.len() <= 60 + 2,
                "{} bytes: {written}",
                written.len()
            );
            assert!(cut.ends_with('…'), "{cut}");
        }
    }
}
