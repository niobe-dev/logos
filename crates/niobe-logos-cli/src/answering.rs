// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The answers `logos mcp` and `logos serve` give: a decision recorded, a
//! part read through its facets, a level of the graph or of the structure read, each as the
//! shapes of `niobe-logos-proto` and each cut to its budget.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use niobe_logos_cli::attention::shared::{Edited, RULE, RULE_SAID, Shared};
use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph::{self, Graph, Loaded};
use niobe_logos_cli::history::{self, History};
use niobe_logos_cli::proofs;
use niobe_logos_cli::reading::kind;
use niobe_logos_cli::store::{self, Records};
use niobe_logos_cli::structure::written::Written;
use niobe_logos_cli::structure::{self, ReadFrom, Structure};
use niobe_logos_cli::worked::{Done, Worked};
use niobe_logos_core::ids::{ModelId, SessionId};
use niobe_logos_core::node::NodeKind;
use niobe_logos_core::node::Tree;
use niobe_logos_core::time::Timestamp;
use niobe_logos_core::work::{CodeChanges, WorkType};
use niobe_logos_core::{
    About, Anchor, Attention, Author, CommitId, HeldBy, NodeId, RepoPath, Tokens,
};
use niobe_logos_proto::answer::{
    AgentEdits, AttentionRead, ChangedSince, Code, CommitSeen, Compiler, Component, ComponentIs,
    Decided, Decision, Decisions, Edits, FindRead, Generated, GraphRead, Held, Kept, Landed,
    LeftOut, Link, Marked, NodeRead, Part, Place, Proof, ProofQuoted, ProofStands, Proofs, Quoted,
    QuotedText, RuleHeld, StructureFrom, StructureRead, Tier, TokenRow, Totals, Unread, Work,
    WorkRow,
};
use niobe_logos_proto::ask::{self, By};
use niobe_logos_proto::budget::{Measure, Spend};
use niobe_logos_records::written_time;
use niobe_logos_repo::{Added, Limits, Refusal, Root};

use crate::claims::{self, Claimed, Kept as KeptRecords};
use crate::deciding::{self, Decide, Listed, Outcome, Stand};
use crate::finding;
use crate::naming;
use crate::origin::{Origin, Origins};
use crate::proving::{self, Proven};
use crate::{
    Failure, NO_REPOSITORY, Place as Here, bring_attention_of, failed, index_listed, index_syntax,
    indexing, languages_now, place,
};
use niobe_logos_core::{Freshness, Sha256};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// What `work` says of how it was read.
const WORK_SAID: &str = "read from git, merges left out: each commit's type of work is its subject's conventional type or emoji, else unknown; its lines are put on the parts that held them, a part since renamed or moved followed to where it is now and one since gone counted on the narrowest part still there that held it; lines add up the tree, and a commit is counted once on each part however many of the parts under it it changed; a question reads at most 200 commits not read before, the newest, and `logos index` the newest 5,000";

/// What `proofs` says of how its reports are read.
const PROOFS_SAID: &str = "read from the reports code-proof left in .code-proof/breeze/, each its agent's check of its own encoding of the code, tied to the code by a native comparison and never a proof of the code itself; a report is on each function its headline names that the file it checked holds, else on the file, and stands while the function reads as the run's unchanged copy of the source has it, or, where the run kept none, while the file holds the bytes the run checked; its text is quoted as written, each field to 2,000 characters";

/// The most commits a decision's answer names as having changed its parts
/// since; the rest are counted.
const CHANGED_SHOWN: usize = 5;

/// Records the decision `asked`, by `by`: an agent whose model and session
/// are not known where none.
pub(crate) fn decide(asked: ask::Decide, by: Option<By>) -> Result<Decided, Failure> {
    let author = author(by)?;
    let outcome = deciding::record(&Decide::asked(asked), author)?;
    Ok(decided(&outcome))
}

/// The author `by` names, checked as a record holds one.
pub(crate) fn author(by: Option<By>) -> Result<Author, Failure> {
    match by {
        Some(By::Person) => Ok(Author::Person),
        Some(By::Agent { model, session }) => Ok(Author::Agent {
            model: model
                .as_deref()
                .map(ModelId::new)
                .transpose()
                .map_err(failed)?,
            session: session
                .as_deref()
                .map(SessionId::new)
                .transpose()
                .map_err(failed)?,
        }),
        None => Ok(Author::Agent {
            model: None,
            session: None,
        }),
    }
}

/// What recording a decision did, as an answer says it.
fn decided(outcome: &Outcome) -> Decided {
    let decision = outcome.recorded.decision();
    let parts: Vec<Held> = deciding::anchors(&outcome.recorded)
        .into_iter()
        .map(|anchor| held(anchor, None))
        .collect();
    let (landed, said) = match decision.about() {
        About::Named(_) => (Landed::Named, "recorded on the part named".to_owned()),
        About::Diff(anchors) => (
            Landed::Changed,
            format!(
                "no part was named, so it is recorded on {} the working tree changed against the commit checked out",
                match anchors.len() {
                    1 => "the part".to_owned(),
                    many => format!("the {many} parts"),
                }
            ),
        ),
        About::Root => (
            Landed::Repository,
            "no part was named and nothing in the working tree differs from the commit checked out, so it is recorded on the whole repository".to_owned(),
        ),
    };
    Decided {
        record: outcome.written.name(),
        landed,
        said,
        parts,
        by: by(decision.author()),
        kept: Kept {
            place: place_of(outcome.kept.private),
            path: outcome.kept.path.clone(),
            already_there: outcome.kept.added == Added::AlreadyThere,
        },
    }
}

/// A part a record holds, and how it stands where `stand` says.
fn held(anchor: &Anchor, stand: Option<&Stand<'_>>) -> Held {
    let freshness = stand.map(|stand| stand(anchor));
    Held {
        part: anchor.node().to_string(),
        held_by: deciding::held_by(anchor.part()).to_owned(),
        stands: freshness
            .as_ref()
            .map(|freshness| deciding::standing(anchor.part(), freshness)),
        unchanged: freshness.as_ref().map(deciding::unchanged),
    }
}

fn by(author: &Author) -> By {
    match author {
        Author::Person => By::Person,
        Author::Agent { model, session } => By::Agent {
            model: model.as_ref().map(|model| model.as_str().to_owned()),
            session: session.as_ref().map(|session| session.as_str().to_owned()),
        },
    }
}

pub(crate) const fn place_of(private: bool) -> Place {
    match private {
        true => Place::Private,
        false => Place::Shared,
    }
}

/// The repository here, its index brought up to date with its files.
pub(crate) fn refreshed() -> Result<Here, Failure> {
    let mut here = place()?;
    index_syntax(&mut here, Instant::now())?;
    Ok(here)
}

/// What a server keeps between answers: the repository opened once, and
/// the graph, the history and the turns read from it, each kept under what
/// it was read from.
///
/// Every answer asks the disk again what moved — git for the files, the
/// commit checked out and what is uncommitted, Niobe's store and the CLI's
/// transcripts for turns, the records directory for decisions — before it
/// reads a thing, and what was kept is used only where nothing it was read
/// from moved: so an answer is never older than the disk at the moment it
/// was asked. The graph is kept under the key the index keeps a built graph
/// under, which moves with any file, the commit checked out, a compiler
/// run, a language or the build of Logos it is made from; the history and
/// the turns, put on that graph's parts, go with it, the history kept while
/// it was read whole and the turns while no new turn was read. The records,
/// which cost nothing to read again, are read again for every answer. An
/// index another process wrote since the last answer, or one removed or
/// replaced on disk, drops everything kept.
#[derive(Default)]
pub(crate) struct Serving {
    opened: Option<Opened>,
    code: Option<Built>,
    worked: Option<KeptWorked>,
    turns: Option<Shared>,
}

/// The repository opened, and the index as it was the last time it was
/// looked at.
struct Opened {
    here: Here,
    /// The index's file, by its device and inode.
    file: Option<(u64, u64)>,
    /// What [`Index::written_elsewhere`] read then.
    elsewhere: i64,
}

/// A graph and what it was built from, under its key.
struct Built {
    key: Option<Sha256>,
    loaded: Loaded,
    graph: Graph,
}

/// The commits read, put on the graph kept.
struct KeptWorked {
    /// Whether the history was read whole, none of it left for later.
    whole: bool,
    worked: Worked,
}

/// The device and inode of the file at `path`, where it is there.
fn identity(path: &Path) -> Option<(u64, u64)> {
    std::fs::metadata(path)
        .ok()
        .map(|metadata| (metadata.dev(), metadata.ino()))
}

impl Serving {
    /// The repository, opened again where its index's file is not the one
    /// it opened or another process wrote it since, which drops everything
    /// kept; and the files git lists, the index brought up to date with
    /// them.
    fn listed(&mut self) -> Result<indexing::Listed, Failure> {
        let reopen = self
            .opened
            .as_ref()
            .is_none_or(|opened| identity(opened.here.index.path()) != opened.file);
        if reopen {
            let here = place()?;
            let elsewhere = here.index.written_elsewhere().map_err(failed)?;
            self.forget();
            self.opened = Some(Opened {
                file: identity(here.index.path()),
                here,
                elsewhere,
            });
        }
        let opened = self
            .opened
            .as_mut()
            .ok_or_else(|| failed("the repository is not open"))?;
        let elsewhere = opened.here.index.written_elsewhere().map_err(failed)?;
        if elsewhere != opened.elsewhere {
            opened.elsewhere = elsewhere;
            self.forget();
        }
        let opened = self
            .opened
            .as_mut()
            .ok_or_else(|| failed("the repository is not open"))?;
        let (languages, refused) = languages_now();
        opened.here.languages = languages;
        opened.here.refused_languages = refused;
        let listed = indexing::ask(opened.here.git.as_ref(), &opened.here.root).map_err(failed)?;
        index_listed(&mut opened.here, &listed)?;
        Ok(listed)
    }

    /// Everything kept from the index, dropped.
    fn forget(&mut self) {
        self.code = None;
        self.worked = None;
        self.turns = None;
    }

    /// The graph's key as the index holds it now, and the graph built again
    /// where it is not the one kept.
    fn code(&mut self) -> Result<(), Failure> {
        let here = &self
            .opened
            .as_ref()
            .ok_or_else(|| failed("the repository is not open"))?
            .here;
        let key = graph::key_now(&here.index, &here.root, &here.languages).map_err(failed)?;
        if key.is_some() && self.code.as_ref().is_some_and(|code| code.key == key) {
            return Ok(());
        }
        let loaded = graph::load(&here.index, &here.root)
            .map_err(failed)?
            .ok_or_else(|| failed("the repository is not indexed"))?;
        let graph = loaded.graph(&here.languages).map_err(failed)?;
        self.code = Some(Built { key, loaded, graph });
        self.worked = None;
        self.turns = None;
        Ok(())
    }

    /// The repository brought up to date and its graph, for an answer that
    /// reads the code alone.
    fn read(&mut self) -> Result<Read<'_>, Failure> {
        self.listed()?;
        self.code()?;
        self.view()
    }

    /// The repository brought up to date, its graph, and what its parts'
    /// figures are read from beyond its code, for an answer that reads them.
    fn answering(&mut self) -> Result<(Read<'_>, Sources<'_>), Failure> {
        let listed = self.listed()?;
        self.code()?;
        let Self {
            opened,
            code,
            worked,
            turns,
        } = self;
        let here = &mut opened
            .as_mut()
            .ok_or_else(|| failed("the repository is not open"))?
            .here;
        let code = code
            .as_ref()
            .ok_or_else(|| failed("the repository is not read"))?;
        let tree = code.graph.tree();
        if !worked.as_ref().is_some_and(|kept| kept.whole) {
            let history = match &here.git {
                Some(git) => history::read(
                    git,
                    &mut here.index,
                    &here.root,
                    history::ASKED,
                    &here.languages,
                )
                .map_err(failed)?,
                None => History::none(),
            };
            *worked = Some(KeptWorked {
                whole: history.whole,
                worked: Worked::new(tree, &history),
            });
        }
        let brought = bring_attention_of(here, &listed.paths)?;
        if brought.sources > 0 || turns.is_none() {
            let kept = here.index.attention(&here.root).map_err(failed)?;
            *turns = Some(Shared::new(tree, &kept).map_err(failed)?);
        }
        let here = &opened
            .as_ref()
            .ok_or_else(|| failed("the repository is not open"))?
            .here;
        let shared = store::read_all(
            &Root::open(&here.root).map_err(failed)?,
            &deciding::shared_dir(),
        )
        .map_err(failed)?;
        let sources = Sources {
            worked: &worked
                .as_ref()
                .ok_or_else(|| failed("the history is not read"))?
                .worked,
            shared_out: turns
                .as_ref()
                .ok_or_else(|| failed("the turns are not read"))?,
            in_git: here.git.is_some(),
            unread: brought.unread,
            origins: deciding::origins(here.git.as_ref(), &here.root, &shared)?,
            shared,
            private: deciding::private_records(&here.root)?,
            now: Now::new(code.loaded.files()),
            listed: listed.paths,
        };
        let read = Read {
            here,
            loaded: &code.loaded,
            graph: &code.graph,
        };
        Ok((read, sources))
    }

    /// What is kept, borrowed for one answer.
    fn view(&self) -> Result<Read<'_>, Failure> {
        let here = &self
            .opened
            .as_ref()
            .ok_or_else(|| failed("the repository is not open"))?
            .here;
        let code = self
            .code
            .as_ref()
            .ok_or_else(|| failed("the repository is not read"))?;
        Ok(Read {
            here,
            loaded: &code.loaded,
            graph: &code.graph,
        })
    }
}

/// The repository as an answer reads it: indexed again where it changed,
/// and its graph built.
struct Read<'k> {
    here: &'k Here,
    loaded: &'k Loaded,
    graph: &'k Graph,
}

/// What a part's figures are read from beyond its code: the commits read,
/// the turns shared out to the parts, and the decisions recorded.
struct Sources<'k> {
    worked: &'k Worked,
    shared_out: &'k Shared,
    /// Whether there is a repository for `worked` to be read from; its
    /// figures are not known where there is none, and are never given as
    /// zero.
    in_git: bool,
    /// Why a source of turns was not read, where one was not.
    unread: Option<String>,
    shared: Records,
    private: Records,
    origins: Origins,
    now: Now,
    /// Every file listed.
    listed: Vec<RepoPath>,
}

impl Sources<'_> {
    /// The decisions of both kinds, and where each shared one came from.
    const fn records(&self) -> claims::Sources<'_> {
        claims::Sources {
            shared: &self.shared,
            private: &self.private,
            origins: &self.origins,
        }
    }
}

/// How each part a record holds stands now, by the index and, for a path
/// it does not read, by the disk under `root`.
pub(crate) fn standing<'a>(now: &'a Now, root: &'a Path) -> impl Fn(&Anchor) -> Freshness + 'a {
    move |anchor: &Anchor| anchor.freshness(&now.seen(anchor, |path| deciding::on_disk(root, path)))
}

/// Each of `ids`' figures with the parts under it, each summed as its facet
/// in the part's own answer sums it.
fn totals(tree: &Tree, ids: &[&NodeId], sources: &Sources, stand: &Stand<'_>) -> Vec<Totals> {
    let decisions = deciding::standing_under(tree, ids, &sources.records(), stand);
    ids.iter()
        .zip(decisions)
        .map(|(id, decisions)| {
            let tokens = sources.shared_out.all(id).total();
            let changes = sources.worked.all(id);
            let all = changes.all();
            Totals {
                tokens: tokens
                    .input
                    .saturating_add(tokens.output)
                    .saturating_add(tokens.cache_write),
                cache_read: tokens.cache_read,
                lines: sources
                    .in_git
                    .then_some(all.added.saturating_add(all.removed)),
                fixes: sources
                    .in_git
                    .then_some(changes.get(WorkType::BugFix).commits),
                decisions,
            }
        })
        .collect()
}

/// The parts directly under `id`, each with its totals.
fn children(tree: &Tree, id: &NodeId, sources: &Sources, stand: &Stand<'_>) -> Vec<Part> {
    let ids: Vec<&NodeId> = tree.children(id).map(|child| child.id()).collect();
    let totals = totals(tree, &ids, sources, stand);
    ids.into_iter()
        .zip(totals)
        .map(|(child, totals)| part(tree, child, totals))
        .collect()
}

/// The part `asked` names, read through each of its facets, each entry
/// measured against the budget as `M` says the answer is written.
pub(crate) fn node<M: Measure>(
    serving: &mut Serving,
    asked: &ask::Node,
) -> Result<NodeRead, Failure> {
    let (read, sources) = serving.answering()?;
    let tree = read.graph.tree();
    let id = naming::part_named(tree, read.loaded, asked.part.as_deref())?;
    let attention = attention(sources.shared_out, &id, sources.unread.clone());
    let found = tree
        .get(&id)
        .ok_or_else(|| failed("the part left the tree while it was read"))?;
    let worked = &sources.worked;
    let stand = standing(&sources.now, &read.here.root);
    let gathered = deciding::gathered(tree, &id, &sources.records(), &stand);
    let reports = proving::read(read.here, read.loaded)?;
    let proven = proving::placed(read.here, read.loaded, &reports)?;
    let proofs_on: Vec<Proof> = proving::under(tree, &id, &proven)
        .into_iter()
        .map(proof)
        .collect();
    let proofs_total = proofs_on.len();
    let mut since = Since::new(read.here, tree, worked);
    let all: Vec<Decision> = gathered
        .shown
        .iter()
        .map(|one| {
            let mut listed = decision(one, &stand, &proven);
            if deciding::on_changed_code(one.recorded, &stand) {
                listed.changed_since = since.changed(one.recorded);
            }
            listed
        })
        .collect();

    let total = all.len();
    let children = children(tree, &id, &sources, &stand);
    let links = sibling_links(tree, read.graph, &id)?;
    // The decisions first, to half the budget, since they are what no
    // reading of the code gives back; then what the code holds and uses;
    // then more decisions with whatever is left.
    let mut spend = Spend::<M>::measured(asked.budget);
    let half = spend.tokens() / 2;
    let (mut shown, rest) = spend.fill_below(all, half);
    let (children, children_left) = spend.fill(children);
    let (links, links_left) = spend.fill(links);
    let (proofs_shown, proofs_left) = spend.fill(proofs_on);
    let (more, left) = spend.fill(rest);
    shown.extend(more);

    Ok(NodeRead {
        part: id.to_string(),
        kind: kind(found.kind()).to_owned(),
        name: found.name().to_owned(),
        parent: found.parent().map(ToString::to_string),
        code: Code {
            children,
            links,
            tier: tier(read.loaded, read.graph),
            left_out: LeftOut {
                parts: children_left.len(),
                links: links_left.len(),
            },
        },
        decisions: Decisions {
            total,
            on_changed_code: gathered
                .shown
                .iter()
                .filter(|one| deciding::on_changed_code(one.recorded, &stand))
                .count(),
            superseded: gathered.superseded,
            withdrawn: gathered.withdrawn.len(),
            unreadable: unreadable(&sources.shared, &sources.private),
            left_out: left.len(),
            shown,
        },
        work: work(&sources, &id),
        attention,
        proofs: Proofs {
            said: PROOFS_SAID.to_owned(),
            shown: proofs_shown,
            total: proofs_total,
            unreadable: reports.unread.len(),
            left_out: proofs_left.len(),
        },
        budget: spend.budget(),
    })
}

/// The decisions standing on the file `asked` names and on each part of
/// it, by the lines each part spans: the records alone, with none of the
/// history or the turns a part's facets read, since an editor asks again
/// each time a file is opened or saved.
pub(crate) fn marks(serving: &mut Serving, asked: &ask::Marks) -> Result<Marked, Failure> {
    let read = serving.read()?;
    let path = RepoPath::new(&asked.path).map_err(failed)?;
    let tree = read.graph.tree();
    let is_file = tree
        .get(&NodeId::Path(path.clone()))
        .is_some_and(|found| found.kind() == NodeKind::File);
    let items = read
        .loaded
        .files()
        .find(|(held, _)| **held == path)
        .map(|(_, items)| items.items());
    let (true, Some(items)) = (is_file, items) else {
        return Err(failed(format!(
            "marks are read for a file logos reads, and {} is not one",
            asked.path
        )));
    };
    let kept = KeptRecords::read(read.here)?;
    let now = Now::new(read.loaded.files());
    let stand = standing(&now, &read.here.root);
    Ok(deciding::marked(
        tree,
        items,
        &path,
        &kept.sources(),
        &stand,
    ))
}

/// The parts and the decisions the text `asked` holds finds. Neither the
/// history nor the turns are read for it.
pub(crate) fn find<M: Measure>(
    serving: &mut Serving,
    asked: &ask::Find,
) -> Result<FindRead, Failure> {
    let read = serving.read()?;
    finding::find::<M>(asked, read.loaded, read.graph, read.here, || {
        Ok(Now::new(read.loaded.files()))
    })
}

/// The record files that could not be read as decisions, of any kind,
/// and those left unread past the most a directory is read to.
pub(crate) fn unreadable(shared: &Records, private: &Records) -> usize {
    [shared, private]
        .iter()
        .map(|records| {
            records
                .unreadable
                .len()
                .saturating_add(records.other_kinds.len())
                .saturating_add(records.newer.len())
                .saturating_add(records.left_out)
        })
        .fold(0, usize::saturating_add)
}

/// One decision as an answer lists it.
pub(crate) fn decision(one: &Listed<'_>, stand: &Stand<'_>, proven: &[Proven<'_>]) -> Decision {
    let decision = one.recorded.decision();
    let rule = decision.rule();
    Decision {
        record: one.name.to_owned(),
        quoted: Quoted {
            what: decision.what().as_str().to_owned(),
            why: decision.why().map(|why| why.as_str().to_owned()),
            turned_down: decision
                .turned_down()
                .iter()
                .map(|text| text.as_str().to_owned())
                .collect(),
            rule: rule.map(|rule| rule.text().as_str().to_owned()),
            held_by: rule.and_then(|rule| match rule.held_by() {
                HeldBy::Nothing => None,
                HeldBy::Test(test) => Some(format!("the test {}", test.as_str())),
                HeldBy::Proof(path) => Some(format!("the proof {}", path.as_str())),
            }),
        },
        by: by(decision.author()),
        at: written_time(decision.at()).unwrap_or_default(),
        introduced: one.origin.introduced(),
        superseded_by_someone_else: named(&one.superseded_by_foreign),
        superseded_by_more: more(&one.superseded_by_foreign),
        withdrawn_by_someone_else: named(&one.withdrawn_by_foreign),
        withdrawn_by_more: more(&one.withdrawn_by_foreign),
        parts: deciding::anchors(one.recorded)
            .into_iter()
            .map(|anchor| held(anchor, Some(stand)))
            .collect(),
        place: place_of(one.origin == Origin::Private),
        rule_held: rule.map(|rule| rule_held(rule.held_by(), proven)),
        changed_since: None,
    }
}

fn named(claimed: &Claimed<'_>) -> Vec<String> {
    let names = claimed.named.iter();
    names.map(|name| (*name).to_owned()).collect()
}

fn more(claimed: &Claimed<'_>) -> Option<usize> {
    (claimed.more > 0).then_some(claimed.more)
}

/// What holds a rule, and, where a proof does, its report as it stands.
fn rule_held(held_by: &HeldBy, proven: &[Proven<'_>]) -> RuleHeld {
    let nothing = RuleHeld {
        by: "nothing".to_owned(),
        test: None,
        report: None,
        found: None,
        outcome: None,
        parts: Vec::new(),
    };
    match held_by {
        HeldBy::Nothing => nothing,
        HeldBy::Test(test) => RuleHeld {
            by: "test".to_owned(),
            test: Some(test.as_str().to_owned()),
            ..nothing
        },
        HeldBy::Proof(path) => {
            let on: Vec<&Proven<'_>> = proven
                .iter()
                .filter(|one| {
                    one.report.path == *path || one.report.path.parent().as_ref() == Some(path)
                })
                .collect();
            RuleHeld {
                by: "proof".to_owned(),
                report: Some(path.as_str().to_owned()),
                found: Some(!on.is_empty()),
                outcome: on
                    .first()
                    .and_then(|one| one.report.outcome)
                    .map(|outcome| outcome.name().to_owned()),
                parts: on
                    .iter()
                    .map(|one| ProofStands {
                        part: one.node.to_string(),
                        stands: one.stands.clone(),
                        unchanged: one.unchanged,
                    })
                    .collect(),
                ..nothing
            }
        }
    }
}

/// One report on one part, as an answer lists it.
fn proof(one: &Proven<'_>) -> Proof {
    let report = one.report;
    let quoted = |text: &proofs::Quoted| QuotedText {
        text: text.text.clone(),
        cut: text.cut,
    };
    Proof {
        report: report.path.as_str().to_owned(),
        part: one.node.to_string(),
        outcome: report.outcome.map(|outcome| outcome.name().to_owned()),
        stands: one.stands.clone(),
        unchanged: one.unchanged,
        checked_at: report
            .commit
            .as_ref()
            .map(|commit| commit.as_str().to_owned()),
        introduced: one.origin.introduced(),
        quoted: ProofQuoted {
            entry: quoted(&report.entry),
            said: quoted(&report.said),
            rule: report.rule.as_ref().map(quoted),
            checked: report.checked.as_ref().map(quoted),
            not_checked: report.not_checked.as_ref().map(quoted),
        },
    }
}

/// The code-changes facet of `id`: git's commits by type of work, and the
/// agents' edits; with no repository, the edits alone and why.
fn work(sources: &Sources<'_>, id: &NodeId) -> Work {
    let (worked, shared) = (sources.worked, sources.shared_out);
    let count = |commits: usize| {
        sources
            .in_git
            .then(|| u64::try_from(commits).unwrap_or(u64::MAX))
    };
    let rows = |changes: CodeChanges| -> Vec<WorkRow> {
        changes
            .iter()
            .map(|(work, changes)| WorkRow {
                work: work_name(work).to_owned(),
                commits: changes.commits,
                added: changes.added,
                removed: changes.removed,
            })
            .collect()
    };
    Work {
        read: sources.in_git,
        commits_read: count(worked.read()),
        commits_in_all: count(worked.total()),
        oldest_read: worked.oldest().and_then(|done| seconds(done.commit.at)),
        said: match sources.in_git {
            true => WORK_SAID.to_owned(),
            false => format!("{NO_REPOSITORY}, so no commit to read"),
        },
        own: rows(worked.own(id)),
        with_parts_under: rows(worked.all(id)),
        agents: AgentEdits {
            said: EDITS_SAID.to_owned(),
            own: edits(shared.edited_own(id)),
            with_parts_under: edits(shared.edited_all(id)),
            untied: edits(shared.edited_untied()),
        },
    }
}

/// How the agents' edits are counted, in words.
const EDITS_SAID: &str = "each edit an agent made to a file, as its session recorded it in Niobe's store or the Claude Code CLI's transcript, with the lines it added and removed where the record said enough to count them; an edit is its file's, so a part inside a file has none of its own, and one to a file outside the checkout or not listed by git — a worktree, a scratch copy, another repository — is on no part and counted as untied";

const fn edits(edited: Edited) -> Edits {
    Edits {
        edits: edited.edits,
        counted: edited.counted,
        added: edited.added,
        removed: edited.removed,
    }
}

/// The tokens shared out to `id` and the repository's ledger, `unread`
/// saying why a source was not read where one was not.
fn attention(shared: &Shared, id: &NodeId, unread: Option<String>) -> AttentionRead {
    let rows = |given: &Attention| -> Vec<TokenRow> {
        given
            .iter()
            .map(|(model, tokens)| token_row(model, tokens))
            .collect()
    };
    let ledger = shared.ledger();
    AttentionRead {
        read: true,
        turns_read: u64::try_from(shared.turns()).unwrap_or(u64::MAX),
        turns_tied: u64::try_from(shared.tied()).unwrap_or(u64::MAX),
        rule: RULE.to_owned(),
        said: format!(
            "an estimate: {RULE_SAID}; the measured totals are read from each request's usage record, in Niobe's store and in the Claude Code CLI's transcripts, and every part's own shares and the untied add up to them exactly"
        ),
        unread,
        own: rows(&shared.own(id)),
        with_parts_under: rows(&shared.all(id)),
        measured: ledger
            .iter()
            .map(|(model, entry)| token_row(model, &entry.measured))
            .collect(),
        untied: ledger
            .iter()
            .map(|(model, entry)| token_row(model, &entry.untied))
            .collect(),
    }
}

fn token_row(model: &ModelId, tokens: &Tokens) -> TokenRow {
    TokenRow {
        model: model.as_str().to_owned(),
        input: tokens.input,
        output: tokens.output,
        cache_write: tokens.cache_write,
        cache_read: tokens.cache_read,
    }
}

/// A type of work as an answer names it.
pub(crate) const fn work_name(work: WorkType) -> &'static str {
    match work {
        WorkType::Feature => "feature",
        WorkType::BugFix => "bug fix",
        WorkType::Performance => "performance",
        WorkType::Refactoring => "refactoring",
        WorkType::Tests => "tests",
        WorkType::Docs => "docs",
        WorkType::Upkeep => "upkeep",
        WorkType::Unknown => "unknown",
    }
}

/// A time in seconds since 1970, in UTC as a record writes one.
pub(crate) fn seconds(at: i64) -> Option<String> {
    written_time(Timestamp::from_millis(at.saturating_mul(1000)))
}

/// A commit as an answer names it.
fn seen(done: &Done) -> CommitSeen {
    CommitSeen {
        commit: done.commit.id.as_str().to_owned(),
        at: seconds(done.commit.at).unwrap_or_default(),
        work: work_name(done.work).to_owned(),
        author: done.commit.author.clone(),
        subject: done.commit.subject.clone(),
    }
}

/// The commits that changed a decision's parts since it was recorded, git
/// asked once for each commit decisions were recorded at.
struct Since<'a> {
    here: &'a Here,
    tree: &'a Tree,
    worked: &'a Worked,
    after: HashMap<CommitId, Option<HashSet<CommitId>>>,
}

impl<'a> Since<'a> {
    fn new(here: &'a Here, tree: &'a Tree, worked: &'a Worked) -> Self {
        Self {
            here,
            tree,
            worked,
            after: HashMap::new(),
        }
    }

    /// The commits after the one `recorded` was made at that changed one of
    /// its parts, newest first; none where git cannot say which came after.
    fn changed(&mut self, recorded: &niobe_logos_records::Recorded) -> Option<ChangedSince> {
        let made_at = recorded.decision().commit()?.clone();
        let after = self
            .after
            .entry(made_at.clone())
            .or_insert_with(|| {
                self.here
                    .git
                    .as_ref()?
                    .after(&self.here.root, &made_at, Limits::default())
                    .ok()
                    .map(|ids| ids.into_iter().collect())
            })
            .as_ref()?;
        let mut found: BTreeMap<(std::cmp::Reverse<i64>, &str), &Done> = BTreeMap::new();
        for anchor in deciding::anchors(recorded) {
            if self.tree.get(anchor.node()).is_none() {
                continue;
            }
            for touched in self.worked.touching(self.tree, anchor.node()) {
                if after.contains(&touched.done.commit.id) {
                    found.insert(
                        (
                            std::cmp::Reverse(touched.done.commit.at),
                            touched.done.commit.id.as_str(),
                        ),
                        touched.done,
                    );
                }
            }
        }
        let left_out = found.len().saturating_sub(CHANGED_SHOWN);
        Some(ChangedSince {
            commits: found
                .values()
                .take(CHANGED_SHOWN)
                .map(|done| seen(done))
                .collect(),
            left_out,
        })
    }
}

/// A part of the tree as a list names it, with its totals.
fn part(tree: &Tree, id: &NodeId, totals: Totals) -> Part {
    let found = tree.get(id);
    Part {
        part: id.to_string(),
        kind: found
            .map_or("unknown", |found| kind(found.kind()))
            .to_owned(),
        name: found
            .map(|found| found.name().to_owned())
            .unwrap_or_default(),
        children: tree.children(id).count(),
        totals,
    }
}

/// The links between `id` and the other parts under its parent, the most
/// used first; none for the root.
fn sibling_links(tree: &Tree, graph: &Graph, id: &NodeId) -> Result<Vec<Link>, Failure> {
    let Some(parent) = tree.get(id).and_then(|found| found.parent()) else {
        return Ok(Vec::new());
    };
    let mut links: Vec<Link> = tree
        .links_at(parent, graph.uses())
        .map_err(failed)?
        .iter()
        .filter(|link| link.from() == id || link.to() == id)
        .map(link)
        .collect();
    links.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.from.cmp(&b.from)));
    Ok(links)
}

fn link(link: &niobe_logos_core::Link) -> Link {
    Link {
        from: link.from().to_string(),
        to: link.to().to_string(),
        uses: link.uses(),
        exact: link.exact(),
        through: link.through().map(ToString::to_string),
    }
}

fn tier(loaded: &Loaded, graph: &Graph) -> Tier {
    let counts = graph.counts();
    Tier {
        compilers: loaded
            .runs()
            .iter()
            .map(|run| Compiler {
                tool: run.tool.clone(),
                commit: run
                    .head
                    .as_ref()
                    .map(|head| head.as_str().to_owned())
                    .unwrap_or_default(),
                files: run.files,
                still: run.still,
            })
            .collect(),
        best_effort_files: counts.best_effort,
        unread: loaded
            .snapshot()
            .unread
            .iter()
            .flatten()
            .map(|counted| Unread {
                kind: counted.kind.clone(),
                files: counted.files,
            })
            .collect(),
        generated: loaded
            .snapshot()
            .generated
            .iter()
            .flatten()
            .map(|counted| Generated {
                from: counted.from.clone(),
                files: counted.files,
            })
            .collect(),
    }
}

/// The parts directly under the part `asked` names and the links between
/// them, each entry measured as `M` says the answer is written.
pub(crate) fn graph<M: Measure>(
    serving: &mut Serving,
    asked: &ask::Graph,
) -> Result<GraphRead, Failure> {
    let (read, sources) = serving.answering()?;
    let stand = standing(&sources.now, &read.here.root);
    let tree = read.graph.tree();
    let at = naming::part_named(tree, read.loaded, asked.at.as_deref())?;
    let core_links = tree.links_at(&at, read.graph.uses()).map_err(failed)?;
    let mut weight: BTreeMap<&NodeId, u64> = BTreeMap::new();
    for one in &core_links {
        for end in [one.from(), one.to()] {
            let total = weight.entry(end).or_default();
            *total = total.saturating_add(one.uses());
        }
    }
    let mut parts: Vec<(u64, Part)> = children(tree, &at, &sources, &stand)
        .into_iter()
        .zip(tree.children(&at))
        .map(|(part, child)| (weight.get(child.id()).copied().unwrap_or(0), part))
        .collect();
    parts.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.part.cmp(&b.1.part)));
    let parts: Vec<Part> = parts.into_iter().map(|(_, part)| part).collect();
    let mut links: Vec<Link> = core_links.iter().map(link).collect();
    links.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.from.cmp(&b.from)));

    // The parts first, to half the budget, so a level is never all links
    // between parts it does not list; then the links; then more parts.
    let mut spend = Spend::<M>::measured(asked.budget);
    let half = spend.tokens() / 2;
    let (mut kept_parts, rest) = spend.fill_below(parts, half);
    let (links, links_left) = spend.fill(links);
    let (more, parts_left) = spend.fill(rest);
    kept_parts.extend(more);
    Ok(GraphRead {
        at: at.to_string(),
        left_out: LeftOut {
            parts: parts_left.len(),
            links: links_left.len(),
        },
        parts: kept_parts,
        links,
        tier: tier(read.loaded, read.graph),
        budget: spend.budget(),
    })
}

/// The most paths a component lists that it holds.
const HELD_SHOWN: usize = 50;

/// The level of the structure inside the component `asked` names, and the
/// uses between its components, each entry measured as `M` says the answer
/// is written.
pub(crate) fn structure<M: Measure>(
    serving: &mut Serving,
    asked: &ask::Structure,
) -> Result<StructureRead, Failure> {
    let (read, sources) = serving.answering()?;
    let reader = Root::open(&read.here.root).map_err(failed)?;
    let (written, mut unfit) = written_structure(&reader)?;
    let packages = structure::packages::read(&sources.listed, |path| {
        reader.read_text(path, MANIFEST_MOST).ok()
    });
    let code = structure::Code::of(read.graph.tree(), read.graph.uses());
    let whole = Structure {
        code: &code,
        written: written.as_ref(),
        packages: &packages,
    };
    unfit.extend(whole.unfit());
    let level = whole.level(&asked.at).map_err(failed)?;
    let names: Vec<&str> = level
        .components
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    let named = |at: usize| names.get(at).copied().unwrap_or_default().to_owned();
    let links: Vec<Link> = level
        .joined
        .iter()
        .map(|one| Link {
            from: named(one.from),
            to: named(one.to),
            uses: one.uses,
            exact: one.exact,
            through: None,
        })
        .collect();
    let components: Vec<Component> = level
        .components
        .iter()
        .map(|one| component(read.graph.tree(), &sources, one))
        .collect();
    let (read_from, said) = read_from(level.read_from);

    let mut spend = Spend::<M>::measured(asked.budget);
    let half = spend.tokens() / 2;
    let (mut kept, rest) = spend.fill_below(components, half);
    let (links, links_left) = spend.fill(links);
    let (more, components_left) = spend.fill(rest);
    kept.extend(more);
    Ok(StructureRead {
        at: asked.at.clone(),
        read_from,
        said: said.to_owned(),
        components: kept,
        links,
        tests: level.tests,
        unfit,
        tier: tier(read.loaded, read.graph),
        left_out: LeftOut {
            parts: components_left.len(),
            links: links_left.len(),
        },
        budget: spend.budget(),
    })
}

/// The largest manifest read for the package it names.
const MANIFEST_MOST: u64 = 1 << 20;

/// What `.logos/structure.toml` names, and why it was not read where it is
/// there and was not.
fn written_structure(reader: &Root) -> Result<(Option<Written>, Vec<String>), Failure> {
    let path = RepoPath::new(structure::written::PATH).map_err(failed)?;
    let text = match reader.read_text(&path, structure::written::LARGEST) {
        Ok(text) => text,
        Err(why) if *why.why() == Refusal::Missing => return Ok((None, Vec::new())),
        Err(why) => return Ok((None, vec![format!("not read: {why}")])),
    };
    Ok(match Written::parse(&text) {
        Ok(written) => (Some(written), Vec::new()),
        Err(why) => (
            None,
            vec![format!("{} is not read: {why}", structure::written::PATH)],
        ),
    })
}

/// Who named a level's components, as the answer says it.
const fn read_from(from: ReadFrom) -> (StructureFrom, &'static str) {
    match from {
        ReadFrom::Written => (
            StructureFrom::Written,
            "named in .logos/structure.toml, a claim of whoever wrote it; the links are read off the code",
        ),
        ReadFrom::Packages => (
            StructureFrom::Packages,
            "the packages the manifests name, each with its own description",
        ),
        ReadFrom::Uses => (
            StructureFrom::Uses,
            "modules put into groups by the uses between them, each group called by its largest; .logos/structure.toml can name them and say what each is for",
        ),
        ReadFrom::Modules => (
            StructureFrom::Modules,
            "its modules, each a file or a folder with the file of its name",
        ),
    }
}

/// A component as the answer gives it, its figures those of everything it
/// holds that no other component of its level does.
fn component(tree: &Tree, sources: &Sources<'_>, one: &structure::Component) -> Component {
    let figures = |paths: &[RepoPath]| {
        paths.iter().fold((0_u64, 0_u64, 0_u64), |held, path| {
            let id = NodeId::Path(path.clone());
            let tokens = sources.shared_out.all(&id).total();
            let changed = sources.worked.all(&id).all();
            (
                held.0
                    .saturating_add(tokens.input)
                    .saturating_add(tokens.output)
                    .saturating_add(tokens.cache_write),
                held.1.saturating_add(tokens.cache_read),
                held.2
                    .saturating_add(changed.added)
                    .saturating_add(changed.removed),
            )
        })
    };
    let (held, but) = (figures(&one.holds), figures(&one.but));
    // A folder and the file of its name are one module, drawn by its folder.
    // A folder another component holds a part of is more than its component.
    let part = match one.holds.as_slice() {
        _ if !one.but.is_empty() => None,
        [only] => Some(only),
        several if one.is == structure::Is::Module => several.iter().find(|path| {
            tree.get(&NodeId::Path((*path).clone()))
                .is_some_and(|found| found.kind() == NodeKind::Folder)
        }),
        _ => None,
    };
    Component {
        name: one.name.clone(),
        is: match one.is {
            structure::Is::Component => ComponentIs::Component,
            structure::Is::Group => ComponentIs::Group,
            structure::Is::Module => ComponentIs::Module,
        },
        purpose: one.purpose.clone(),
        holds: one
            .holds
            .iter()
            .take(HELD_SHOWN)
            .map(|path| path.as_str().to_owned())
            .collect(),
        more_held: one.holds.len().saturating_sub(HELD_SHOWN),
        part: part.map(|path| path.as_str().to_owned()),
        files: one.files,
        opens: one.opens,
        label: crate::structure_command::label(&one.name, one.purpose.as_deref()),
        tokens: held.0.saturating_sub(but.0),
        cache_read: held.1.saturating_sub(but.1),
        lines: sources.in_git.then_some(held.2.saturating_sub(but.2)),
    }
}
