// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos decide`, `logos decisions` and `logos init`: a decision recorded
//! on the part it is about, the decisions on a part and under it, counted,
//! and the shared records laid out.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;
use std::time::Instant;

use niobe_logos_cli::anchoring::{self, Asked, OnDisk, Parts};
use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph;
use niobe_logos_cli::store::{self, ATTRIBUTES, README, Records, SHARED};
use niobe_logos_core::decision::TestName;
use niobe_logos_core::node::Tree;
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_core::{
    About, Anchor, Author, Decision, Draft, Freshness, HeldBy, NodeId, Part, RepoPath, Rule,
    Sha256, Symbol, Timestamp,
};
use niobe_logos_proto::answer::{Mark, Marked, Standing};
use niobe_logos_records::{Extensions, Recorded, Written, write, written_time};
use niobe_logos_repo::{Access, Added, Limits, Root};
use niobe_logos_syntax::Item;

use crate::attention_command::grouped;
use crate::origin::{Origin, Origins};
use crate::registering::{self, Scope};
use crate::{Failure, NO_REPOSITORY, PATH_SHOWN, failed, index_syntax, now, place};

/// The most characters of what was decided shown on one line.
const WHAT_SHOWN: usize = 300;

/// What `logos decide` was asked to record.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Decide {
    what: Option<String>,
    why: Option<String>,
    turned_down: Vec<String>,
    about: Option<String>,
    rule: Option<String>,
    test: Option<String>,
    proof: Option<String>,
    supersedes: Option<String>,
    private: bool,
}

/// Why the arguments of `logos decide` could not be read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// An argument it does not take, or one given twice, as it was given.
    Argument(OsString),
    /// What was decided was not given.
    NoWhat,
}

impl Decide {
    /// The decision an agent asked to record, as `logos mcp` and
    /// `logos serve` read it.
    pub(crate) fn asked(asked: niobe_logos_proto::ask::Decide) -> Self {
        Self {
            what: Some(asked.what),
            why: asked.why,
            turned_down: asked.turned_down,
            about: asked.about,
            rule: asked.rule,
            test: asked.test,
            proof: asked.proof,
            supersedes: asked.supersedes,
            private: asked.private,
        }
    }
}

/// Reads the arguments after `decide`: what was decided, then any of the
/// options, each value the argument after its option.
pub(crate) fn parse(args: impl Iterator<Item = OsString>) -> Result<Decide, Refused> {
    let mut asked = Decide::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        let Some(text) = arg.to_str() else {
            return Err(Refused::Argument(arg));
        };
        if text == "--private" && !asked.private {
            asked.private = true;
            continue;
        }
        if text == "--turned-down" {
            let value = value(&mut args, &arg)?;
            asked.turned_down.push(value);
            continue;
        }
        let slot = match text {
            "--why" => &mut asked.why,
            "--about" => &mut asked.about,
            "--rule" => &mut asked.rule,
            "--test" => &mut asked.test,
            "--proof" => &mut asked.proof,
            "--supersedes" => &mut asked.supersedes,
            _ if !text.starts_with("--") => &mut asked.what,
            _ => return Err(Refused::Argument(arg)),
        };
        if slot.is_some() {
            return Err(Refused::Argument(arg));
        }
        *slot = Some(match text.starts_with("--") {
            true => value(&mut args, &arg)?,
            false => text.to_owned(),
        });
    }
    match asked.what {
        Some(_) => Ok(asked),
        None => Err(Refused::NoWhat),
    }
}

/// The argument after the option `option`, as text.
fn value(args: &mut impl Iterator<Item = OsString>, option: &OsString) -> Result<String, Refused> {
    let value = args
        .next()
        .ok_or_else(|| Refused::Argument(option.clone()))?;
    value.into_string().map_err(Refused::Argument)
}

/// Records the decision `asked` holds, on the part it lands on, and says
/// where it landed and where it is kept.
pub(crate) fn run_decide(asked: &Decide) -> Result<String, Failure> {
    record(asked, Author::Person).map(|recorded| decided(&recorded))
}

/// A decision recorded: the record, its bytes as written, and where they
/// are kept.
pub(crate) struct Outcome {
    pub(crate) recorded: Recorded,
    pub(crate) written: Written,
    pub(crate) kept: Kept,
}

/// Records the decision `asked` holds, by `author`, on the part it lands
/// on.
pub(crate) fn record(asked: &Decide, author: Author) -> Result<Outcome, Failure> {
    let mut place = place()?;
    index_syntax(&mut place, Instant::now())?;
    let head = match &place.git {
        Some(git) => git.head(&place.root, Limits::default()).map_err(failed)?,
        None => None,
    };
    let loaded = graph::load(&place.index, &place.root)
        .map_err(failed)?
        .ok_or_else(|| failed("the repository is not indexed"))?;
    let parts = Parts::new(loaded.files());
    let about = match &asked.about {
        Some(written) => {
            let named = Asked::parse(written).map_err(failed)?;
            let anchor = parts
                .named(&named, head.as_ref(), |path| on_disk(&place.root, path))
                .map_err(failed)?;
            About::Named(anchor)
        }
        None => {
            // With no repository nothing says what changed, so the decision
            // is about the whole folder.
            let changes = match &place.git {
                Some(git) => {
                    anchoring::changed(git, &place.root, Limits::default()).map_err(failed)?
                }
                None => Vec::new(),
            };
            let root = Root::open(&place.root).map_err(failed)?;
            let most = u64::try_from(niobe_logos_syntax::LARGEST).unwrap_or(u64::MAX);
            parts
                .diffed(&changes, head.as_ref(), |path| {
                    root.read_text(path, most).ok()
                })
                .map_err(failed)?
        }
    };
    let draft = Draft {
        what: asked.what.clone().unwrap_or_default(),
        why: asked.why.clone(),
        turned_down: asked.turned_down.clone(),
        about,
        author,
        at: Timestamp::from_millis(now() / 1_000_000),
        commit: head,
        rule: rule(asked)?,
        supersedes: superseded(asked)?,
    };
    let recorded = Recorded::new(Decision::new(draft).map_err(failed)?, Extensions::new());
    let written = write(&recorded).map_err(failed)?;
    let kept = match asked.private {
        true => keep_private(&place.root, &written)?,
        false => keep_shared(&place.root, &written)?,
    };
    Ok(Outcome {
        recorded,
        written,
        kept,
    })
}

/// The rule `asked` sets, and what holds it.
fn rule(asked: &Decide) -> Result<Option<Rule>, Failure> {
    let held_by = match (&asked.test, &asked.proof) {
        (None, None) => HeldBy::Nothing,
        (Some(test), None) => HeldBy::Test(TestName::new(test).map_err(failed)?),
        (None, Some(proof)) => HeldBy::Proof(RepoPath::new(proof).map_err(failed)?),
        (Some(_), Some(_)) => {
            return Err(failed("a rule is held by a test or by a proof, not both"));
        }
    };
    match (&asked.rule, &held_by) {
        (Some(text), _) => Rule::new(text, held_by).map(Some).map_err(failed),
        (None, HeldBy::Nothing) => Ok(None),
        (None, HeldBy::Test(_) | HeldBy::Proof(_)) => Err(failed(
            "--test and --proof say what holds the rule --rule sets",
        )),
    }
}

/// The record `asked` corrects, where it names one.
fn superseded(asked: &Decide) -> Result<Option<Sha256>, Failure> {
    asked
        .supersedes
        .as_deref()
        .map(|written| {
            store::superseded_named(written).ok_or_else(|| {
                failed(format!(
                    "`{}` names no record: give its file's name, or its hash",
                    defuse(written, Shape::Line, PATH_SHOWN)
                ))
            })
        })
        .transpose()
}

/// What is at `path` under `root`, a link looked at and not followed.
pub(crate) fn on_disk(root: &Path, path: &RepoPath) -> OnDisk {
    match std::fs::symlink_metadata(root.join(path.as_str())) {
        Ok(found) if found.is_dir() => OnDisk::Folder,
        Ok(found) if found.is_file() => OnDisk::File,
        Ok(_) | Err(_) => OnDisk::Nothing,
    }
}

/// Where a record was kept, in words, and whether it was already there.
pub(crate) struct Kept {
    pub(crate) shown: String,
    pub(crate) added: Added,
    /// Kept on this machine alone.
    pub(crate) private: bool,
    /// The file: from the repository's root where it is shared.
    pub(crate) path: String,
}

fn keep_shared(root: &Path, written: &Written) -> Result<Kept, Failure> {
    let path = shared_dir().child(&written.name()).map_err(failed)?;
    let added = Root::open(root)
        .map_err(failed)?
        .add(&path, written.bytes(), Access::Shared)
        .map_err(failed)?;
    Ok(Kept {
        shown: format!("kept in {}", path.as_str()),
        added,
        private: false,
        path: path.as_str().to_owned(),
    })
}

fn keep_private(root: &Path, written: &Written) -> Result<Kept, Failure> {
    let data = store::data_of_this_process().map_err(failed)?;
    if data.starts_with(root) {
        return Err(failed(format!(
            "the data directory {} is inside the repository, and a private record is kept outside it",
            crate::shown(&data)
        )));
    }
    std::fs::create_dir_all(&data).map_err(failed)?;
    let path = store::private(root)
        .child(&written.name())
        .map_err(failed)?;
    let added = Root::open(&data)
        .map_err(failed)?
        .add(&path, written.bytes(), Access::Owner)
        .map_err(failed)?;
    let at = crate::shown(&data.join(path.as_str()));
    Ok(Kept {
        shown: format!("kept on this machine alone, in {at}"),
        added,
        private: true,
        path: at,
    })
}

pub(crate) fn shared_dir() -> RepoPath {
    RepoPath::new(SHARED).unwrap_or_else(|_| RepoPath::root())
}

/// What `logos decide` says it did.
fn decided(outcome: &Outcome) -> String {
    let Outcome {
        recorded,
        written,
        kept,
    } = outcome;
    let decision = recorded.decision();
    let mut out = format!(
        "decided {}: {}\n",
        short(&written.name()),
        defuse(decision.what().as_str(), Shape::Line, WHAT_SHOWN)
    );
    out.push_str(&about(decision.about(), "  ", None));
    out.push_str(&format!("  {}\n", by(decision.author())));
    match kept.added {
        Added::Written => out.push_str(&format!("  {}\n", kept.shown)),
        Added::AlreadyThere => out.push_str(&format!("  already {}\n", kept.shown)),
    }
    out
}

/// Where a decision landed, in words, each line opening with `indent`.
fn about(about: &About, indent: &str, stand: Option<&Stand<'_>>) -> String {
    let now = |anchor: &Anchor| {
        stand.map_or_else(String::new, |stand| {
            format!(": {}", standing(anchor.part(), &stand(anchor)))
        })
    };
    match about {
        About::Named(anchor) => format!("{indent}about {}{}\n", part(anchor), now(anchor)),
        About::Diff(anchors) => {
            let mut out = format!("{indent}about the uncommitted change, nothing being named:\n");
            for anchor in anchors.iter() {
                out.push_str(&format!("{indent}  {}{}\n", part(anchor), now(anchor)));
            }
            out
        }
        About::Root => format!(
            "{indent}about the whole repository: nothing was named and nothing is changed\n"
        ),
    }
}

/// A part a decision is held on, and by which of its hashes.
fn part(anchor: &Anchor) -> String {
    format!(
        "{} ({})",
        defuse(&anchor.node().to_string(), Shape::Line, PATH_SHOWN),
        held_by(anchor.part())
    )
}

/// Which of a part's hashes a decision is held on, in words.
pub(crate) const fn held_by(part: &Part) -> &'static str {
    match part {
        Part::Item { body: Some(_), .. } => "its signature and body",
        Part::Item { body: None, .. } => "its signature",
        Part::Surface(_) => "its surface",
        Part::Path => "its path",
    }
}

/// How a part stands now, in words.
pub(crate) fn standing(part: &Part, freshness: &Freshness) -> String {
    match freshness {
        Freshness::Fresh => "as it was".to_owned(),
        Freshness::SignatureChanged => match part {
            Part::Surface(_) => "its surface changed since".to_owned(),
            Part::Item { .. } | Part::Path => "its signature changed since".to_owned(),
        },
        Freshness::BodyChanged => "its body changed since".to_owned(),
        Freshness::Moved(node) => format!(
            "moved, unchanged, to {}",
            defuse(&node.to_string(), Shape::Line, PATH_SHOWN)
        ),
        Freshness::Gone => "gone".to_owned(),
        Freshness::Ambiguous(nodes) => format!(
            "gone; the same code stands at {} parts, so which it became is not known",
            nodes.len()
        ),
        Freshness::Unread => "not read now, so not compared".to_owned(),
    }
}

/// Whether a part reads as it was, where it stands now or where it moved.
pub(crate) const fn unchanged(freshness: &Freshness) -> bool {
    match freshness {
        Freshness::Fresh | Freshness::Moved(_) => true,
        Freshness::SignatureChanged
        | Freshness::BodyChanged
        | Freshness::Gone
        | Freshness::Ambiguous(_)
        | Freshness::Unread => false,
    }
}

/// Who decided, as the writer supplied it.
fn by(author: &Author) -> String {
    let shown = |id: Option<&str>| id.map_or_else(|| "unknown".to_owned(), ToOwned::to_owned);
    match author {
        Author::Person => "by a person, no model or session given".to_owned(),
        Author::Agent { model, session } => format!(
            "by an agent, model {}, session {}",
            shown(model.as_ref().map(|model| model.as_str())),
            shown(session.as_ref().map(|session| session.as_str()))
        ),
    }
}

/// A record's name shortened to the twelve hex digits that tell it apart.
pub(crate) fn short(name: &str) -> &str {
    name.get(..12).unwrap_or(name)
}

/// The decisions on the part `asked` names, the root where none, and on
/// everything under it, counted by the parts directly under it.
pub(crate) fn run_decisions(asked: Option<&std::ffi::OsStr>) -> Result<String, Failure> {
    let mut place = place()?;
    index_syntax(&mut place, Instant::now())?;
    let loaded = graph::load(&place.index, &place.root)
        .map_err(failed)?
        .ok_or_else(|| failed("the repository is not indexed"))?;
    let graph = loaded.graph(&place.languages).map_err(failed)?;
    let tree = graph.tree();
    let level = level(asked)?;
    let on_disk_path =
        matches!(&level, NodeId::Path(path) if on_disk(&place.root, path) != OnDisk::Nothing);
    if tree.get(&level).is_none() && !on_disk_path {
        return Err(failed(format!(
            "`{}` is no part the index holds",
            defuse(&level.to_string(), Shape::Line, PATH_SHOWN)
        )));
    }
    let shared = store::read_all(&Root::open(&place.root).map_err(failed)?, &shared_dir())
        .map_err(failed)?;
    let private = private_records(&place.root)?;
    let origins = origins(place.git.as_ref(), &place.root, &shared)?;
    let now = Now::new(loaded.files());
    let stand =
        |anchor: &Anchor| anchor.freshness(&now.seen(anchor, |path| on_disk(&place.root, path)));
    let kept = Sources {
        shared: &shared,
        private: &private,
        origins: &origins,
    };
    Ok(listed(tree, &level, &kept, &stand))
}

/// How a part a record holds stands now.
pub(crate) type Stand<'a> = dyn Fn(&Anchor) -> Freshness + 'a;

/// The part named, as a node of the tree.
pub(crate) fn level(asked: Option<&std::ffi::OsStr>) -> Result<NodeId, Failure> {
    let Some(asked) = asked else {
        return Ok(NodeId::Path(RepoPath::root()));
    };
    let written = asked
        .to_str()
        .ok_or_else(|| failed("a part is named in UTF-8"))?;
    named_level(written)
}

/// The part `written` names, as a node of the tree.
pub(crate) fn named_level(written: &str) -> Result<NodeId, Failure> {
    match Asked::parse(written).map_err(failed)? {
        Asked::Symbol(symbol) => Ok(NodeId::from(symbol)),
        Asked::Path { path, line: None } => Ok(NodeId::Path(path)),
        Asked::Path { line: Some(_), .. } => Err(failed(
            "name a part, not a line, to list the decisions on it",
        )),
    }
}

/// The private records of the repository at `root`; none where the data
/// directory was never made.
pub(crate) fn private_records(root: &Path) -> Result<Records, Failure> {
    let data = store::data_of_this_process().map_err(failed)?;
    match Root::open(&data) {
        Ok(opened) => store::read_all(&opened, &store::private(root)).map_err(failed),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Records::default()),
        Err(error) => Err(failed(error)),
    }
}

/// The records of both kinds, and where each shared one came from.
#[derive(Clone, Copy)]
pub(crate) struct Sources<'a> {
    pub(crate) shared: &'a Records,
    pub(crate) private: &'a Records,
    pub(crate) origins: &'a Origins,
}

/// Where the shared records of `shared` came from; git asked nothing where
/// there are none.
pub(crate) fn origins(
    git: Option<&niobe_logos_repo::Git>,
    root: &Path,
    shared: &Records,
) -> Result<Origins, Failure> {
    match shared.decisions.is_empty() {
        true => Ok(Origins::default()),
        false => Origins::read(git, root, &shared_dir()),
    }
}

/// One decision as it is listed, with where it came from.
pub(crate) struct Listed<'a> {
    pub(crate) name: &'a str,
    pub(crate) recorded: &'a Recorded,
    pub(crate) origin: Origin,
    /// The records that say they supersede this one but may be someone
    /// else's, which hide nothing of the operator's.
    pub(crate) superseded_by_foreign: Vec<&'a str>,
}

/// The decisions on a level and under it that no other supersedes, the
/// newest first, and how many others supersede.
pub(crate) struct Gathered<'a> {
    pub(crate) shown: Vec<Listed<'a>>,
    pub(crate) hidden: usize,
}

/// Every decision of either kind, with where it came from.
fn every<'a>(kept: &Sources<'a>) -> impl Iterator<Item = (&'a str, &'a Recorded, Origin)> {
    let origins = kept.origins;
    let shared = kept.shared.decisions.iter().map(move |(name, recorded)| {
        let origin = shared_dir()
            .child(name)
            .map_or(Origin::Uncommitted, |path| origins.of(&path));
        (name.as_str(), recorded, origin)
    });
    let private = kept
        .private
        .decisions
        .iter()
        .map(|(name, recorded)| (name.as_str(), recorded, Origin::Private));
    shared.chain(private)
}

/// The records each decision names as superseded, apart by whether the
/// one that names it may be someone else's.
struct Supersession<'a> {
    by_own: BTreeSet<Sha256>,
    by_foreign: BTreeMap<Sha256, Vec<&'a str>>,
}

impl<'a> Supersession<'a> {
    fn of(kept: &Sources<'a>) -> Self {
        let mut found = Self {
            by_own: BTreeSet::new(),
            by_foreign: BTreeMap::new(),
        };
        for (name, recorded, origin) in every(kept) {
            let Some(hash) = recorded.decision().supersedes() else {
                continue;
            };
            match origin.foreign() {
                true => found.by_foreign.entry(*hash).or_default().push(name),
                false => {
                    found.by_own.insert(*hash);
                }
            }
        }
        found
    }

    /// Whether the record `name` is hidden: superseded by one of the
    /// operator's, or itself possibly someone else's and superseded by any.
    /// A record that may be someone else's never hides the operator's, so
    /// where nothing says whose either is, it hides none.
    fn hides(&self, name: &str, origin: &Origin) -> bool {
        store::superseded_named(name).is_some_and(|hash| {
            self.by_own.contains(&hash)
                || (origin.foreign()
                    && *origin != Origin::Unsaid
                    && self.by_foreign.contains_key(&hash))
        })
    }

    /// The records possibly someone else's that say they supersede `name`.
    fn foreign_over(&self, name: &str) -> Vec<&'a str> {
        store::superseded_named(name)
            .and_then(|hash| self.by_foreign.get(&hash).cloned())
            .unwrap_or_default()
    }
}

/// The decisions under `level`: the operator's own first, then those that
/// may be someone else's, so that records a clone brought cannot push the
/// operator's out of a budget; each group the newest first by when each
/// says it was made, a time still to come read as now.
pub(crate) fn gathered<'a>(
    tree: &Tree,
    level: &NodeId,
    kept: &Sources<'a>,
    stand: &Stand<'_>,
) -> Gathered<'a> {
    let supersession = Supersession::of(kept);
    let (mut shown, mut hidden) = (Vec::new(), 0_usize);
    for (name, recorded, origin) in every(kept) {
        let on = places(recorded, stand)
            .iter()
            .any(|at| step(tree, at, level) != Step::Outside);
        if !on {
            continue;
        }
        match supersession.hides(name, &origin) {
            true => hidden = hidden.saturating_add(1),
            false => shown.push(Listed {
                name,
                recorded,
                superseded_by_foreign: supersession.foreign_over(name),
                origin,
            }),
        }
    }
    let now = Timestamp::from_millis(now() / 1_000_000);
    shown.sort_by(|a, b| {
        let at = |one: &Listed<'_>| one.recorded.decision().at().min(now);
        a.origin
            .foreign()
            .cmp(&b.origin.foreign())
            .then_with(|| at(b).cmp(&at(a)))
            .then_with(|| a.name.cmp(b.name))
    });
    Gathered { shown, hidden }
}

/// How many decisions no other supersedes lie on each of `parts` or under
/// it, as [`gathered`] lists them for one, each record's places worked out
/// once however many parts it is counted against.
pub(crate) fn standing_under(
    tree: &Tree,
    parts: &[&NodeId],
    kept: &Sources<'_>,
    stand: &Stand<'_>,
) -> Vec<u64> {
    let supersession = Supersession::of(kept);
    let mut counts = vec![0_u64; parts.len()];
    for (name, recorded, origin) in every(kept) {
        if supersession.hides(name, &origin) {
            continue;
        }
        let at = places(recorded, stand);
        for (count, part) in counts.iter_mut().zip(parts) {
            if at
                .iter()
                .any(|place| step(tree, place, part) != Step::Outside)
            {
                *count = count.saturating_add(1);
            }
        }
    }
    counts
}

/// The most parts of a file a `marks` answer lists, the rest counted.
const MARKS_MOST: usize = 10_000;

/// The decisions no other supersedes standing on the file at `path` and on
/// each of its `items` by the lines it spans, as [`gathered`] lists them for
/// the file, each counted once on each part it holds there. A decision on
/// a part the code no longer holds is on none of them, since nothing says
/// which file held it.
pub(crate) fn marked(
    tree: &Tree,
    items: &[Item],
    path: &RepoPath,
    kept: &Sources<'_>,
    stand: &Stand<'_>,
) -> Marked {
    let file = NodeId::Path(path.clone());
    let spans: BTreeMap<&Symbol, &Item> = items.iter().map(|item| (item.symbol(), item)).collect();
    let mut on_file = Standing::default();
    let mut on: BTreeMap<&Symbol, Standing> = BTreeMap::new();
    for one in gathered(tree, &file, kept, stand).shown {
        let rule = one.recorded.decision().rule().is_some();
        let theirs = one.origin.foreign();
        let held: BTreeSet<NodeId> = places(one.recorded, stand).into_iter().collect();
        for place in &held {
            let standing = match place {
                NodeId::Path(_) if *place == file => &mut on_file,
                NodeId::Symbol(symbol) => match spans.get_key_value(symbol.as_ref()) {
                    Some((symbol, _)) => on.entry(symbol).or_default(),
                    None => continue,
                },
                NodeId::Path(_) => continue,
            };
            count(standing, rule, theirs);
        }
    }
    let mut marks: Vec<Mark> = on
        .into_iter()
        .filter_map(|(symbol, standing)| {
            let item = spans.get(symbol)?;
            Some(Mark {
                part: symbol.to_string(),
                first: item.span().first_line(),
                last: item.span().last_line(),
                decisions: standing.decisions,
                rules: standing.rules,
                theirs: standing.theirs,
            })
        })
        .collect();
    marks.sort_by(|a, b| (a.first, a.last, &a.part).cmp(&(b.first, b.last, &b.part)));
    let left_out = marks.len().saturating_sub(MARKS_MOST);
    marks.truncate(MARKS_MOST);
    Marked {
        path: path.as_str().to_owned(),
        file: on_file,
        marks,
        left_out,
    }
}

/// One more decision on a part: setting a rule where `rule`, and possibly
/// someone else's where `theirs`.
fn count(standing: &mut Standing, rule: bool, theirs: bool) {
    standing.decisions = standing.decisions.saturating_add(1);
    if rule {
        standing.rules = standing.rules.saturating_add(1);
    }
    if theirs {
        standing.theirs = standing.theirs.saturating_add(1);
    }
}

/// Whether any part `recorded` holds no longer stands as it was.
pub(crate) fn on_changed_code(recorded: &Recorded, stand: &Stand<'_>) -> bool {
    anchors(recorded)
        .iter()
        .any(|anchor| !unchanged(&stand(anchor)))
}

/// The decisions under `level`, counted and listed.
fn listed(tree: &Tree, level: &NodeId, kept: &Sources<'_>, stand: &Stand<'_>) -> String {
    let Gathered { shown, hidden } = gathered(tree, level, kept, stand);
    let shown_level = match level {
        NodeId::Path(path) if path.is_root() => "the repository's root".to_owned(),
        other => defuse(&other.to_string(), Shape::Line, PATH_SHOWN),
    };
    let changed = shown
        .iter()
        .filter(|one| on_changed_code(one.recorded, stand))
        .count();
    let mut out = format!("decisions on {shown_level}: {}", shown.len());
    let notes: Vec<String> = [
        (changed > 0).then(|| format!("{changed} on code changed since")),
        (hidden > 0).then(|| format!("{hidden} superseded, hidden")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !notes.is_empty() {
        out.push_str(&format!(" ({})", notes.join("; ")));
    }
    out.push('\n');
    out.push_str(&counted(tree, level, &shown_level, &shown, stand));
    for one in &shown {
        out.push_str(&entry(one, stand));
    }
    out.push_str(&unread(kept.shared, kept.private));
    out
}

/// How many of `shown` are on `level` itself and on each part directly
/// under it.
fn counted(
    tree: &Tree,
    level: &NodeId,
    shown_level: &str,
    shown: &[Listed<'_>],
    stand: &Stand<'_>,
) -> String {
    let mut itself = 0_usize;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for one in shown {
        let steps: Vec<Step> = places(one.recorded, stand)
            .iter()
            .map(|at| step(tree, at, level))
            .collect();
        if steps.contains(&Step::Itself) {
            itself = itself.saturating_add(1);
        }
        let children: BTreeSet<&String> = steps
            .iter()
            .filter_map(|step| match step {
                Step::Under(child) => Some(child),
                Step::Itself | Step::Outside => None,
            })
            .collect();
        for child in children {
            let count = counts.entry(child.clone()).or_default();
            *count = count.saturating_add(1);
        }
    }
    let mut out = String::new();
    if itself > 0 {
        out.push_str(&format!("  on {shown_level} itself: {itself}\n"));
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (name, count) in counts {
        out.push_str(&format!(
            "  {}: {count}\n",
            defuse(&name, Shape::Line, PATH_SHOWN)
        ));
    }
    out
}

/// One decision, listed.
fn entry(one: &Listed<'_>, stand: &Stand<'_>) -> String {
    let decision = one.recorded.decision();
    let when = written_time(decision.at())
        .and_then(|at| at.get(..16).map(|minute| minute.replacen('T', " ", 1)))
        .unwrap_or_default();
    let mut out = format!(
        "\n{}  {when} UTC  {}\n    {}\n",
        short(one.name),
        by(decision.author()),
        defuse(decision.what().as_str(), Shape::Line, WHAT_SHOWN)
    );
    out.push_str(&about(decision.about(), "    ", Some(stand)));
    out.push_str(&provenance(one));
    out
}

/// Where a listed decision came from, and the records possibly someone
/// else's that say they supersede it, which hide nothing.
pub(crate) fn provenance(one: &Listed<'_>) -> String {
    let mut out = format!("    {}\n", one.origin.short());
    for over in &one.superseded_by_foreign {
        out.push_str(&format!(
            "    {} says it supersedes this, but may be someone else's, so this stays shown\n",
            short(over)
        ));
    }
    out
}

/// The record files that were not read as decisions, and why.
fn unread(shared: &Records, private: &Records) -> String {
    let mut out = String::new();
    let unreadable: Vec<&(String, String)> = shared
        .unreadable
        .iter()
        .chain(&private.unreadable)
        .collect();
    if !unreadable.is_empty() {
        out.push_str(&format!("\nnot read: {}\n", unreadable.len()));
        for (name, why) in unreadable {
            out.push_str(&format!(
                "  {}: {}\n",
                short(name),
                defuse(why, Shape::Line, PATH_SHOWN)
            ));
        }
    }
    let other = shared
        .other_kinds
        .len()
        .saturating_add(private.other_kinds.len());
    if other > 0 {
        out.push_str(&format!(
            "\nof a kind this version does not know: {other}\n"
        ));
    }
    let newer = shared.newer.len().saturating_add(private.newer.len());
    if newer > 0 {
        out.push_str(&format!("\nwritten by a newer version of logos: {newer}\n"));
    }
    let left_out = shared.left_out.saturating_add(private.left_out);
    if left_out > 0 {
        out.push_str(&format!(
            "\nleft out: {left_out}, past the {} entries or {} MiB a directory of records is read to\n",
            grouped(store::MOST as u64),
            store::BYTES_MOST / (1024 * 1024)
        ));
    }
    out
}

/// The nodes a decision is about: the root for one about the whole
/// repository.
fn places(recorded: &Recorded, stand: &Stand<'_>) -> Vec<NodeId> {
    match recorded.decision().about() {
        About::Named(_) | About::Diff(_) => anchors(recorded)
            .into_iter()
            .map(|anchor| match stand(anchor) {
                Freshness::Moved(node) => node,
                Freshness::Fresh
                | Freshness::SignatureChanged
                | Freshness::BodyChanged
                | Freshness::Gone
                | Freshness::Ambiguous(_)
                | Freshness::Unread => anchor.node().clone(),
            })
            .collect(),
        About::Root => vec![NodeId::Path(RepoPath::root())],
    }
}

/// The parts a record holds; none for the whole repository.
pub(crate) fn anchors(recorded: &Recorded) -> Vec<&Anchor> {
    match recorded.decision().about() {
        About::Named(anchor) => vec![anchor],
        About::Diff(anchors) => anchors.iter().collect(),
        About::Root => Vec::new(),
    }
}

/// Where a node stands against a level.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// It is the level, or lies under it with no part between that is
    /// known: a symbol the code no longer holds, under the root.
    Itself,
    /// It lies under the part of this name directly under the level.
    Under(String),
    /// It is not under the level.
    Outside,
}

/// Where `node` stands against `level`: by the tree where the tree holds
/// it, by its path where it is a path the tree does not hold, as a file
/// the index does not read is not.
fn step(tree: &Tree, node: &NodeId, level: &NodeId) -> Step {
    let root = matches!(level, NodeId::Path(path) if path.is_root());
    let mut below: Option<NodeId> = None;
    let mut at = node.clone();
    loop {
        if &at == level {
            return below.map_or(Step::Itself, |child| Step::Under(name_of(tree, &child)));
        }
        let up = match tree.get(&at) {
            Some(found) => found.parent().cloned(),
            None => match &at {
                NodeId::Path(path) => path.parent().map(NodeId::Path),
                NodeId::Symbol(_) => None,
            },
        };
        match up {
            Some(parent) => {
                below = Some(at);
                at = parent;
            }
            None if root => return Step::Itself,
            None => return Step::Outside,
        }
    }
}

/// The name a node is shown by under the one holding it.
fn name_of(tree: &Tree, node: &NodeId) -> String {
    let name = match (tree.get(node), node) {
        (Some(found), _) if !found.name().is_empty() => Some(found.name().to_owned()),
        (_, NodeId::Path(path)) => path.name().map(ToOwned::to_owned),
        (Some(_) | None, NodeId::Symbol(_)) => None,
    };
    name.unwrap_or_else(|| node.to_string())
}

/// Lays out the shared records' directory, says whether a remote is on a
/// host that serves public repositories, and registers the MCP server at
/// `scope`.
pub(crate) fn run_init(scope: Scope) -> Result<String, Failure> {
    let place = place()?;
    let root = Root::open(&place.root).map_err(failed)?;
    let mut out = format!("records are kept in {SHARED}/, committed with the code\n");
    for (name, bytes) in [("README.md", README), (".gitattributes", ATTRIBUTES)] {
        let path = shared_dir().child(name).map_err(failed)?;
        let added = root
            .add(&path, bytes.as_bytes(), Access::Shared)
            .map_err(failed)?;
        let done = match added {
            Added::Written => "made",
            Added::AlreadyThere => "already there",
        };
        out.push_str(&format!("  {} {done}\n", path.as_str()));
    }
    let remotes = match &place.git {
        Some(git) => git
            .remotes(&place.root, Limits::default())
            .map_err(failed)?,
        None => {
            out.push_str(&format!(
                "  {NO_REPOSITORY}, so whose a record under .logos/ is reads as not known; `logos decide --private` keeps one on this machine as yours\n"
            ));
            Vec::new()
        }
    };
    for (name, url) in remotes {
        if store::on_public_host(&url) {
            out.push_str(&format!(
                "  records under .logos/ are committed with the code: if {} is public, so are they; `logos decide --private` keeps one on this machine\n",
                defuse(&name, Shape::Line, PATH_SHOWN)
            ));
        }
    }
    out.push_str(&registering::register(&place.root, scope)?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_records_left_out_of_both_kinds_are_said_with_the_bounds_they_were_past() {
        let shared = Records {
            left_out: 3,
            ..Records::default()
        };
        let private = Records {
            left_out: 2,
            ..Records::default()
        };

        let said = unread(&shared, &private);

        assert_eq!(
            said,
            "\nleft out: 5, past the 100,000 entries or 128 MiB a directory of records is read to\n"
        );
        assert_eq!(unread(&Records::default(), &Records::default()), "");
    }

    fn parsed(args: &[&str]) -> Result<Decide, Refused> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn the_arguments_of_decide_are_what_was_decided_and_its_options() {
        let asked = parsed(&[
            "Refuse it.",
            "--why",
            "Because.",
            "--turned-down",
            "Cut it.",
            "--turned-down",
            "Keep it.",
            "--about",
            "src/a.rs:3",
            "--private",
        ])
        .expect("read");
        assert_eq!(asked.what.as_deref(), Some("Refuse it."));
        assert_eq!(asked.why.as_deref(), Some("Because."));
        assert_eq!(asked.turned_down, ["Cut it.", "Keep it."]);
        assert_eq!(asked.about.as_deref(), Some("src/a.rs:3"));
        assert!(asked.private);
    }

    #[test]
    fn decide_refuses_an_option_twice_an_unknown_one_one_with_no_value_and_no_what() {
        assert_eq!(
            parsed(&["a", "--why", "x", "--why", "y"]),
            Err(Refused::Argument(OsString::from("--why")))
        );
        assert_eq!(
            parsed(&["a", "b"]),
            Err(Refused::Argument(OsString::from("b")))
        );
        assert_eq!(
            parsed(&["a", "--fast"]),
            Err(Refused::Argument(OsString::from("--fast")))
        );
        assert_eq!(
            parsed(&["a", "--about"]),
            Err(Refused::Argument(OsString::from("--about")))
        );
        assert_eq!(parsed(&["--private"]), Err(Refused::NoWhat));
        assert_eq!(
            parsed(&["a", "--private", "--private"]),
            Err(Refused::Argument(OsString::from("--private")))
        );
    }
}
