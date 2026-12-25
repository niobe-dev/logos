// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Uses rolled up to links on random trees, against counts worked out by
//! walking each use's own parents rather than by the tree's lookup.
//!
//! Each seed lays out folders, files, types and functions at random, makes
//! random uses between the parts inside files, and holds every link at
//! every level to the uses whose two ends sit under two different children
//! of that level: their count, how many are exact, each kind's count, how
//! many came directly and through each part, and the part they pass through
//! — the narrowest holding every part one names, where one names any and
//! none came directly, under the level and neither end of the link.

#![allow(
    clippy::expect_used,
    reason = "a test fails loudly where a value it built cannot be built"
)]

use std::collections::BTreeMap;

use niobe_logos_core::label::Label;
use niobe_logos_core::{
    Known, LinkKind, Node, NodeId, NodeKind, RepoPath, Route, Symbol, Tree, Use,
};

/// A small generator, so a failing seed can be run again on its own.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).expect("a count fits"))
            .expect("a remainder below a usize fits")
    }
}

/// A random tree: its nodes, each node's parent, and which may use or be
/// used — the parts inside files.
struct Laid {
    nodes: Vec<Node>,
    parent: BTreeMap<NodeId, NodeId>,
    code: Vec<NodeId>,
    containers: Vec<NodeId>,
}

fn path(written: &str) -> NodeId {
    NodeId::Path(RepoPath::new(written).expect("a path the test writes is one"))
}

fn symbol(written: &str) -> NodeId {
    NodeId::from(Symbol::parse(written).expect("a symbol the test writes is one"))
}

fn lay_out(random: &mut Seeded) -> Laid {
    let root = path("");
    let mut laid = Laid {
        nodes: vec![Node::new(root.clone(), NodeKind::Folder, None).expect("the root")],
        parent: BTreeMap::new(),
        code: Vec::new(),
        containers: vec![root.clone()],
    };
    let mut folders = vec![String::new()];
    for n in 0..random.below(6) {
        let above = folders[random.below(folders.len())].clone();
        let name = join(&above, &format!("d{n}"));
        add(&mut laid, path(&name), NodeKind::Folder, path(&above));
        folders.push(name);
    }
    let mut holders = Vec::new();
    for n in 0..1 + random.below(8) {
        let above = folders[random.below(folders.len())].clone();
        let file = path(&join(&above, &format!("f{n}.rs")));
        add(&mut laid, file.clone(), NodeKind::File, path(&above));
        holders.push(file);
    }
    for n in 0..1 + random.below(30) {
        let above = holders[random.below(holders.len())].clone();
        let (id, kind) = match random.below(2) {
            0 => (symbol(&format!("cargo p . t{n}#")), NodeKind::Type),
            _ => (symbol(&format!("cargo p . f{n}().")), NodeKind::Function),
        };
        add(&mut laid, id.clone(), kind, above);
        laid.code.push(id.clone());
        holders.push(id);
    }
    laid
}

fn join(above: &str, name: &str) -> String {
    match above.is_empty() {
        true => name.to_owned(),
        false => format!("{above}/{name}"),
    }
}

fn add(laid: &mut Laid, id: NodeId, kind: NodeKind, parent: NodeId) {
    laid.nodes
        .push(Node::new(id.clone(), kind, Some(parent.clone())).expect("a node of its kind"));
    laid.parent.insert(id.clone(), parent);
    laid.containers.push(id);
}

const KINDS: [LinkKind; 4] = [
    LinkKind::Calls,
    LinkKind::References,
    LinkKind::Imports,
    LinkKind::Implements,
];

fn random_uses(random: &mut Seeded, laid: &Laid) -> Vec<Use> {
    let guess = Label::new("guess").expect("a label");
    (0..random.below(60))
        .map(|_| Use {
            from: laid.code[random.below(laid.code.len())].clone(),
            to: laid.code[random.below(laid.code.len())].clone(),
            kind: KINDS[random.below(KINDS.len())],
            known: match random.below(3) {
                0 => Known::BestEffort(guess.clone()),
                _ => Known::Exact,
            },
            route: match random.below(4) {
                0 => Route::Direct,
                1 => Route::Unwritten,
                // Few parts to pass through, so links whose every use names
                // the same one are common enough to be tried.
                _ => Route::Through(
                    laid.containers[random.below(laid.containers.len().min(3))].clone(),
                ),
            },
            line: None,
        })
        .collect()
}

/// The node just under `level` on the way up from `id`, by walking parents.
fn under(laid: &Laid, level: &NodeId, id: &NodeId) -> Option<NodeId> {
    let mut at = id.clone();
    loop {
        let above = laid.parent.get(&at)?;
        if above == level {
            return Some(at);
        }
        at = above.clone();
    }
}

/// What a link should hold, worked out use by use.
#[derive(Debug, PartialEq, Eq)]
struct Expected {
    uses: u64,
    exact: u64,
    by_kind: BTreeMap<LinkKind, u64>,
    routes: Vec<Route>,
}

fn expected(laid: &Laid, level: &NodeId, uses: &[Use]) -> BTreeMap<(NodeId, NodeId), Expected> {
    let mut all: BTreeMap<(NodeId, NodeId), Expected> = BTreeMap::new();
    for one in uses {
        let (Some(from), Some(to)) = (under(laid, level, &one.from), under(laid, level, &one.to))
        else {
            continue;
        };
        if from == to {
            continue;
        }
        let entry = all.entry((from, to)).or_insert(Expected {
            uses: 0,
            exact: 0,
            by_kind: BTreeMap::new(),
            routes: Vec::new(),
        });
        entry.uses += 1;
        entry.exact += u64::from(one.known == Known::Exact);
        *entry.by_kind.entry(one.kind).or_insert(0) += 1;
        entry.routes.push(one.route.clone());
    }
    all
}

/// `id` and every part above it, by walking parents.
fn ancestry(laid: &Laid, id: &NodeId) -> Vec<NodeId> {
    let mut all = vec![id.clone()];
    while let Some(above) = all.last().and_then(|at| laid.parent.get(at)) {
        all.push(above.clone());
    }
    all
}

/// The part a link from `from` to `to` under `level` passes through.
fn through(
    laid: &Laid,
    level: &NodeId,
    ends: (&NodeId, &NodeId),
    routes: &[Route],
) -> Option<NodeId> {
    if routes.contains(&Route::Direct) {
        return None;
    }
    let parts: Vec<&NodeId> = routes
        .iter()
        .filter_map(|route| match route {
            Route::Through(part) => Some(part),
            Route::Direct | Route::Unwritten => None,
        })
        .collect();
    let (first, rest) = parts.split_first()?;
    let holding = ancestry(laid, first).into_iter().find(|candidate| {
        rest.iter()
            .all(|part| ancestry(laid, part).contains(candidate))
    })?;
    let strictly_under = holding != *level && ancestry(laid, &holding).contains(level);
    (strictly_under && holding != *ends.0 && holding != *ends.1).then_some(holding)
}

/// How many routes came directly, and through each part.
fn passed(routes: &[Route]) -> (u64, BTreeMap<NodeId, u64>) {
    let mut direct = 0;
    let mut parts = BTreeMap::new();
    for route in routes {
        match route {
            Route::Direct => direct += 1,
            Route::Through(part) => *parts.entry(part.clone()).or_insert(0) += 1,
            Route::Unwritten => {}
        }
    }
    (direct, parts)
}

#[test]
fn every_link_at_every_level_counts_the_uses_between_the_parts_under_its_two_ends() {
    let mut links_seen = 0_u64;
    let mut passing = 0_u64;
    for seed in 0..500 {
        let mut random = Seeded(seed);
        let laid = lay_out(&mut random);
        let tree = Tree::new(laid.nodes.clone()).expect("a laid-out tree is one");
        let uses = random_uses(&mut random, &laid);
        for level in &laid.containers {
            let links = tree
                .links_at(level, &uses)
                .expect("every use names the tree");
            let want = expected(&laid, level, &uses);
            assert_eq!(links.len(), want.len(), "seed {seed}, level {level}");
            for link in links {
                let key = (link.from().clone(), link.to().clone());
                let wanted = want.get(&key).expect("a link the uses make");
                assert_eq!(link.uses(), wanted.uses, "seed {seed}, level {level}");
                assert_eq!(link.exact(), wanted.exact, "seed {seed}, level {level}");
                assert_eq!(
                    link.by_kind(),
                    &wanted.by_kind,
                    "seed {seed}, level {level}"
                );
                assert_eq!(
                    link.through(),
                    through(&laid, level, (&key.0, &key.1), &wanted.routes).as_ref(),
                    "seed {seed}, level {level}"
                );
                if link.through().is_some() {
                    passing += 1;
                }
                let (direct, parts) = passed(&wanted.routes);
                assert_eq!(link.direct(), direct, "seed {seed}, level {level}");
                assert_eq!(link.passed(), &parts, "seed {seed}, level {level}");
                links_seen += 1;
            }
        }
    }
    assert!(links_seen > 2_000, "the seeds made {links_seen} links");
    assert!(passing > 100, "{passing} links passed through a part");
}
