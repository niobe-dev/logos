// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The answers `logos mcp` and `logos serve` give: a decision recorded, a
//! part read through its facets, a level of the graph read, each as the
//! shapes of `niobe-logos-proto` and each cut to its budget.

use std::collections::BTreeMap;
use std::time::Instant;

use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph::{self, Graph, Loaded};
use niobe_logos_cli::store::{self, Records};
use niobe_logos_core::ids::{ModelId, SessionId};
use niobe_logos_core::node::{NodeKind, Tree};
use niobe_logos_core::{About, Anchor, Author, HeldBy, NodeId, RepoPath};
use niobe_logos_proto::answer::{
    Code, Compiler, Decided, Decision, Decisions, GraphRead, Held, Introduced, Kept, Landed,
    LeftOut, Link, NodeRead, NotRead, Part, Place, Quoted, Tier,
};
use niobe_logos_proto::ask::{self, By};
use niobe_logos_proto::budget::Spend;
use niobe_logos_records::written_time;
use niobe_logos_repo::{Added, Limits, Root};

use crate::deciding::{self, Decide, Gathered, Listed, Outcome, Stand};
use crate::{Failure, Place as Here, failed, index_syntax, place};

/// What `work` says until Logos reads the type of work done on a part.
const WORK_UNREAD: &str =
    "not read yet: this version of logos does not read the type of work done on a part";

/// What `attention` says until Logos reads the attention a part had.
const ATTENTION_UNREAD: &str =
    "not read yet: this version of logos does not read how much attention a part has had";

/// Records the decision `asked`, by `by`: an agent whose model and session
/// are not known where none.
pub(crate) fn decide(asked: ask::Decide, by: Option<By>) -> Result<Decided, Failure> {
    let author = author(by)?;
    let outcome = deciding::record(&Decide::asked(asked), author)?;
    Ok(decided(&outcome))
}

/// The author `by` names, checked as a record holds one.
fn author(by: Option<By>) -> Result<Author, Failure> {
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

const fn place_of(private: bool) -> Place {
    match private {
        true => Place::Private,
        false => Place::Shared,
    }
}

/// The repository as an answer reads it: indexed again where it changed,
/// and its graph built.
struct Read {
    here: Here,
    loaded: Loaded,
    graph: Graph,
}

fn read() -> Result<Read, Failure> {
    let mut here = place()?;
    index_syntax(&mut here, Instant::now())?;
    let loaded = graph::load(&here.index, &here.root)
        .map_err(failed)?
        .ok_or_else(|| failed("the repository is not indexed"))?;
    let graph = loaded.graph().map_err(failed)?;
    Ok(Read {
        here,
        loaded,
        graph,
    })
}

/// The part `written` names, the root where none, as the tree holds it.
fn part_named(tree: &Tree, written: Option<&str>) -> Result<NodeId, Failure> {
    let id = match written {
        None => NodeId::Path(RepoPath::root()),
        Some(written) => deciding::named_level(written.trim_end_matches('/'))?,
    };
    match tree.get(&id) {
        Some(_) => Ok(id),
        None => Err(failed(format!(
            "`{id}` is no part the index holds; `graph` lists the parts under the root"
        ))),
    }
}

/// The part `asked` names, read through each of its facets.
pub(crate) fn node(asked: &ask::Node) -> Result<NodeRead, Failure> {
    let read = read()?;
    let tree = read.graph.tree();
    let id = part_named(tree, asked.part.as_deref())?;
    let found = tree
        .get(&id)
        .ok_or_else(|| failed("the part left the tree while it was read"))?;
    let shared = store::read_all(
        &Root::open(&read.here.root).map_err(failed)?,
        &deciding::shared_dir(),
    )
    .map_err(failed)?;
    let private = deciding::private_records(&read.here.root)?;
    let now = Now::new(read.loaded.files());
    let root = read.here.root.clone();
    let stand = |anchor: &Anchor| {
        anchor.freshness(&now.seen(anchor, |path| deciding::on_disk(&root, path)))
    };
    let gathered = deciding::gathered(tree, &id, &shared, &private, &stand);
    let introduced = introduced(&read.here, &gathered)?;
    let all: Vec<Decision> = gathered
        .shown
        .iter()
        .map(|one| decision(one, &stand, &introduced))
        .collect();

    let total = all.len();
    let children: Vec<Part> = tree
        .children(&id)
        .map(|child| part(tree, child.id()))
        .collect();
    let links = sibling_links(tree, &read.graph, &id)?;
    // The decisions first, to half the budget, since they are what no
    // reading of the code gives back; then what the code holds and uses;
    // then more decisions with whatever is left.
    let mut spend = Spend::new(asked.budget);
    let half = spend.tokens() / 2;
    let (mut shown, rest) = spend.fill_below(all, half);
    let (children, children_left) = spend.fill(children);
    let (links, links_left) = spend.fill(links);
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
            tier: tier(&read.loaded, &read.graph),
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
            superseded: gathered.hidden,
            unreadable: unreadable(&shared, &private),
            left_out: left.len(),
            shown,
        },
        work: NotRead {
            read: false,
            why: WORK_UNREAD.to_owned(),
        },
        attention: NotRead {
            read: false,
            why: ATTENTION_UNREAD.to_owned(),
        },
        budget: spend.budget(),
    })
}

/// The record files that could not be read as decisions, of any kind.
fn unreadable(shared: &Records, private: &Records) -> usize {
    [shared, private]
        .iter()
        .map(|records| {
            records
                .unreadable
                .len()
                .saturating_add(records.other_kinds.len())
                .saturating_add(records.newer.len())
        })
        .fold(0, usize::saturating_add)
}

/// The commit that added each shared record of `gathered`, by its file's
/// name; none asked of git where no shared record is listed.
fn introduced(here: &Here, gathered: &Gathered<'_>) -> Result<BTreeMap<String, String>, Failure> {
    if gathered.shown.iter().all(|one| one.private) {
        return Ok(BTreeMap::new());
    }
    if here
        .git
        .head(&here.root, Limits::default())
        .map_err(failed)?
        .is_none()
    {
        return Ok(BTreeMap::new());
    }
    let added = here
        .git
        .added(&here.root, &deciding::shared_dir(), Limits::default())
        .map_err(failed)?;
    Ok(added
        .into_iter()
        .filter_map(|(path, commit)| {
            path.name()
                .map(|name| (name.to_owned(), commit.as_str().to_owned()))
        })
        .collect())
}

/// One decision as an answer lists it.
fn decision(
    one: &Listed<'_>,
    stand: &Stand<'_>,
    introduced: &BTreeMap<String, String>,
) -> Decision {
    let decision = one.recorded.decision();
    let rule = decision.rule();
    let commit = (!one.private)
        .then(|| introduced.get(one.name).cloned())
        .flatten();
    let said = match (one.private, &commit) {
        (true, _) => "kept on this machine alone, never committed".to_owned(),
        (false, Some(_)) => "added in that commit".to_owned(),
        (false, None) => "not committed yet".to_owned(),
    };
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
        introduced: Introduced { commit, said },
        parts: deciding::anchors(one.recorded)
            .into_iter()
            .map(|anchor| held(anchor, Some(stand)))
            .collect(),
        place: place_of(one.private),
    }
}

/// A part of the tree as a list names it.
fn part(tree: &Tree, id: &NodeId) -> Part {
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
    }
}

const fn kind(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Folder => "folder",
        NodeKind::File => "file",
        NodeKind::Namespace => "module",
        NodeKind::Type => "type",
        NodeKind::Function => "function",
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
        compiler: loaded.precise().map(|(tool, head, files)| Compiler {
            tool: tool.to_owned(),
            commit: head
                .map(|head| head.as_str().to_owned())
                .unwrap_or_default(),
            files,
            still: counts.compiled,
        }),
        best_effort_files: counts.best_effort,
    }
}

/// The parts directly under the part `asked` names and the links between
/// them.
pub(crate) fn graph(asked: &ask::Graph) -> Result<GraphRead, Failure> {
    let read = read()?;
    let tree = read.graph.tree();
    let at = part_named(tree, asked.at.as_deref())?;
    let core_links = tree.links_at(&at, read.graph.uses()).map_err(failed)?;
    let mut weight: BTreeMap<&NodeId, u64> = BTreeMap::new();
    for one in &core_links {
        for end in [one.from(), one.to()] {
            let total = weight.entry(end).or_default();
            *total = total.saturating_add(one.uses());
        }
    }
    let mut parts: Vec<(u64, Part)> = tree
        .children(&at)
        .map(|child| {
            (
                weight.get(child.id()).copied().unwrap_or(0),
                part(tree, child.id()),
            )
        })
        .collect();
    parts.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.part.cmp(&b.1.part)));
    let parts: Vec<Part> = parts.into_iter().map(|(_, part)| part).collect();
    let mut links: Vec<Link> = core_links.iter().map(link).collect();
    links.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.from.cmp(&b.from)));

    // The parts first, to half the budget, so a level is never all links
    // between parts it does not list; then the links; then more parts.
    let mut spend = Spend::new(asked.budget);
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
        tier: tier(&read.loaded, &read.graph),
        budget: spend.budget(),
    })
}
