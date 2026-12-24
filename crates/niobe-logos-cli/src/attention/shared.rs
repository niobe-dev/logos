// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Each turn's tokens shared out over the tree as it stands: each model's
//! tokens of each kind divided among the places the turn's calls worked on,
//! a place once for each call that worked there, by largest remainder so
//! the shares add up to the turn's to the token. A place since gone lands
//! on the narrowest part still there around it, as a commit's change does.
//!
//! A turn whose calls worked on no place in the repository shares nothing:
//! its tokens stay in the ledger as not tied to code, so each model's
//! measured total is what the parts were given plus what was not tied.
//!
//! The lines the agents' edits changed are not shared: each edit is its
//! file's, as the session recorded it, summed up the tree, whether or not
//! its turn spent tokens. An edit to a file outside the checkout — a
//! worktree, a scratch copy, another repository — or to one git does not
//! list is on no part, and is counted apart as not tied to code.

use std::collections::{BTreeMap, HashMap};

use niobe_logos_core::attention::{Ledger, LedgerError};
use niobe_logos_core::node::{Total, Tree};
use niobe_logos_core::{Attention, Label, ModelId, NodeId, Tokens};
use niobe_logos_index::{KeptTurn, Spent};

use crate::worked::placed_on;

/// The rule a part's tokens are shared out by, as its figure names it.
pub const RULE: &str = "turn-places";

/// The rule in words.
pub const RULE_SAID: &str = "each turn's tokens shared among the places its calls worked on, \
                             a place once for each call that worked there";

/// The edits the agents made to a part's files: how many, how many of them
/// said enough to count their lines, and those lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edited {
    /// The edits.
    pub edits: u64,
    /// Those whose lines were counted.
    pub counted: u64,
    /// The lines they added.
    pub added: u64,
    /// The lines they removed.
    pub removed: u64,
}

impl Total for Edited {
    fn add(&mut self, other: &Self) {
        self.edits = self.edits.saturating_add(other.edits);
        self.counted = self.counted.saturating_add(other.counted);
        self.added = self.added.saturating_add(other.added);
        self.removed = self.removed.saturating_add(other.removed);
    }
}

/// The tokens each part was given, the repository's ledger, and the edits
/// the agents made.
#[derive(Debug, Clone)]
pub struct Shared {
    own: BTreeMap<NodeId, Attention>,
    all: BTreeMap<NodeId, Attention>,
    ledger: Ledger,
    turns: usize,
    tied: usize,
    edited_own: BTreeMap<NodeId, Edited>,
    edited_all: BTreeMap<NodeId, Edited>,
    edited_untied: Edited,
}

impl Shared {
    /// The turns `kept` shared out over `tree`.
    pub fn new(tree: &Tree, kept: &[KeptTurn]) -> Result<Self, LedgerError> {
        let rule = Label::new(RULE).ok();
        let none = HashMap::new();
        let mut measured: BTreeMap<ModelId, Tokens> = BTreeMap::new();
        let mut own: BTreeMap<NodeId, Attention> = BTreeMap::new();
        let mut turns = 0_usize;
        let mut tied = 0_usize;
        let mut edited_own: BTreeMap<NodeId, Edited> = BTreeMap::new();
        let mut edited_untied = Edited::default();
        for one in kept {
            for change in &one.turn.changes {
                let (added, removed) = change.lines.unwrap_or_default();
                let edit = Edited {
                    edits: 1,
                    counted: u64::from(change.lines.is_some()),
                    added,
                    removed,
                };
                match &change.file {
                    Some(file) => edited_own
                        .entry(placed_on(tree, file, file, &none))
                        .or_default()
                        .add(&edit),
                    None => edited_untied.add(&edit),
                }
            }
            let spent: Vec<(ModelId, Tokens)> = one
                .turn
                .spent
                .iter()
                .filter_map(|spent| Some((ModelId::new(&spent.model).ok()?, tokens(spent))))
                .collect();
            if spent.is_empty() {
                continue;
            }
            turns = turns.saturating_add(1);
            for (model, tokens) in &spent {
                measured.entry(model.clone()).or_default().add(tokens);
            }
            let mut weights: BTreeMap<NodeId, u64> = BTreeMap::new();
            for place in &one.turn.places {
                let node = placed_on(tree, &place.node, &place.file, &none);
                *weights.entry(node).or_default() += 1;
            }
            let (Some(rule), false) = (rule.as_ref(), weights.is_empty()) else {
                continue;
            };
            tied = tied.saturating_add(1);
            let weighted: Vec<u64> = weights.values().copied().collect();
            for (model, tokens) in &spent {
                let Some(shares) = tokens.apportion(&weighted) else {
                    continue;
                };
                for (node, share) in weights.keys().zip(shares) {
                    let given =
                        Attention::shared(rule.clone(), BTreeMap::from([(model.clone(), share)]));
                    own.entry(node.clone()).or_default().add(&given);
                }
            }
        }
        let mut given = Attention::default();
        own.values().for_each(|figure| given.add(figure));
        let ledger = Ledger::settle(measured, &given)?;
        let all = tree.rolled_up(&own).unwrap_or_default();
        let edited_all = tree.rolled_up(&edited_own).unwrap_or_default();
        Ok(Self {
            own,
            all,
            ledger,
            turns,
            tied,
            edited_own,
            edited_all,
            edited_untied,
        })
    }

    /// The tokens `node` was given itself, the parts under it left out.
    #[must_use]
    pub fn own(&self, node: &NodeId) -> Attention {
        self.own.get(node).cloned().unwrap_or_default()
    }

    /// The tokens `node` and every part under it were given.
    #[must_use]
    pub fn all(&self, node: &NodeId) -> Attention {
        self.all.get(node).cloned().unwrap_or_default()
    }

    /// The edits the agents made to `node`'s own file, the parts under it
    /// left out; none for a part inside a file, since an edit is its file's.
    #[must_use]
    pub fn edited_own(&self, node: &NodeId) -> Edited {
        self.edited_own.get(node).copied().unwrap_or_default()
    }

    /// The edits the agents made to `node`'s files and every part's under it.
    #[must_use]
    pub fn edited_all(&self, node: &NodeId) -> Edited {
        self.edited_all.get(node).copied().unwrap_or_default()
    }

    /// The edits the agents made to files no part holds: outside the
    /// checkout, or not listed by git.
    #[must_use]
    pub const fn edited_untied(&self) -> Edited {
        self.edited_untied
    }

    /// Each model's measured total and what of it was not tied to code.
    #[must_use]
    pub const fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// How many turns spent tokens; a turn that spent none, a command the
    /// CLI answered itself among them, is none.
    #[must_use]
    pub const fn turns(&self) -> usize {
        self.turns
    }

    /// How many of those worked on a place in the repository.
    #[must_use]
    pub const fn tied(&self) -> usize {
        self.tied
    }
}

const fn tokens(spent: &Spent) -> Tokens {
    Tokens {
        input: spent.input,
        output: spent.output,
        cache_write: spent.cache_write,
        cache_read: spent.cache_read,
    }
}
