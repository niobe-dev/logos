// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Which decisions no longer stand: those another decision supersedes and
//! those a withdrawal takes back, read off what the records say of each
//! other and of whose each is.
//!
//! A record that may be someone else's claims what it likes and hides none
//! of the operator's: it is named beside the decision it claims, which stays
//! shown.

use std::collections::{BTreeMap, BTreeSet};

use niobe_logos_cli::store::{self, Records};
use niobe_logos_core::{Sha256, Withdrawal};
use niobe_logos_records::Recorded;
use niobe_logos_repo::Root;

use crate::deciding::{self, shared_dir};
use crate::origin::{Origin, Origins};
use crate::{Failure, Place, failed};

/// The records of both kinds, and where each shared one came from.
#[derive(Clone, Copy)]
pub(crate) struct Sources<'a> {
    pub(crate) shared: &'a Records,
    pub(crate) private: &'a Records,
    pub(crate) origins: &'a Origins,
}

impl<'a> Sources<'a> {
    /// Every decision of either kind, with where it came from.
    pub(crate) fn decisions(&self) -> impl Iterator<Item = (&'a str, &'a Recorded, Origin)> {
        self.with_origins(&self.shared.decisions, &self.private.decisions)
    }

    /// Every withdrawal of either kind, with where it came from.
    fn withdrawals(&self) -> impl Iterator<Item = (&'a str, &'a Withdrawal, Origin)> {
        self.with_origins(&self.shared.withdrawals, &self.private.withdrawals)
    }

    fn with_origins<T>(
        &self,
        shared: &'a [(String, T)],
        private: &'a [(String, T)],
    ) -> impl Iterator<Item = (&'a str, &'a T, Origin)> {
        let origins = self.origins;
        let shared = shared.iter().map(move |(name, held)| {
            let origin = shared_dir()
                .child(name)
                .map_or(Origin::Uncommitted, |path| origins.of(&path));
            (name.as_str(), held, origin)
        });
        let private = private
            .iter()
            .map(|(name, held)| (name.as_str(), held, Origin::Private));
        shared.chain(private)
    }
}

/// The records of both kinds as they are kept now, and where each shared
/// one came from.
pub(crate) struct Kept {
    pub(crate) shared: Records,
    pub(crate) private: Records,
    origins: Origins,
}

impl Kept {
    /// Reads the records of the repository `place`.
    pub(crate) fn read(place: &Place) -> Result<Self, Failure> {
        let root = Root::open(&place.root).map_err(failed)?;
        let shared = store::read_all(&root, &shared_dir()).map_err(failed)?;
        Ok(Self {
            private: deciding::private_records(&place.root)?,
            origins: deciding::origins(place.git.as_ref(), &place.root, &shared)?,
            shared,
        })
    }

    pub(crate) const fn sources(&self) -> Sources<'_> {
        Sources {
            shared: &self.shared,
            private: &self.private,
            origins: &self.origins,
        }
    }
}

/// Why a decision is hidden.
#[derive(Clone)]
pub(crate) enum Hidden<'a> {
    /// Taken back by this withdrawal.
    Withdrawn(Taken<'a>),
    /// Replaced by the decision of this name.
    Superseded(&'a str),
}

/// A withdrawal that takes a decision back.
#[derive(Clone)]
pub(crate) struct Taken<'a> {
    pub(crate) withdrawal: &'a Withdrawal,
    /// Where the withdrawal came from: possibly someone else, where the
    /// decision may be theirs too.
    pub(crate) origin: Origin,
}

/// What the records claim of each decision, those that hold told from those
/// that are only claimed.
#[derive(Default)]
pub(crate) struct Claims<'a> {
    withdrawn: BTreeMap<Sha256, Taken<'a>>,
    superseded: BTreeMap<Sha256, &'a str>,
    withdrawals_claimed: BTreeMap<Sha256, Vec<&'a str>>,
    supersessions_claimed: BTreeMap<Sha256, Vec<&'a str>>,
}

/// A decision's claim to supersede another, waiting to be judged.
struct Claimant<'a> {
    name: &'a str,
    supersedes: Option<Sha256>,
    foreign: bool,
}

impl<'a> Claims<'a> {
    /// What the records of `kept` claim of each other.
    pub(crate) fn of(kept: &Sources<'a>) -> Self {
        let mut claims = Self::default();
        let mut guarded = BTreeSet::new();
        let mut claimants: BTreeMap<Sha256, Claimant<'a>> = BTreeMap::new();
        for (name, recorded, origin) in kept.decisions() {
            let Some(hash) = store::record_named(name) else {
                continue;
            };
            // A record kept both ways is the operator's own.
            let foreign = origin.foreign();
            if !foreign || origin == Origin::Unsaid {
                guarded.insert(hash);
            }
            let claimant = claimants.entry(hash).or_insert(Claimant {
                name,
                supersedes: recorded.decision().supersedes().copied(),
                foreign,
            });
            claimant.foreign &= foreign;
        }
        claims.take_back(kept, &guarded);
        claims.supersede(&claimants, &guarded);
        claims
    }

    /// Reads what each withdrawal takes back: it holds where it is the
    /// operator's, or where what it names is not one of `guarded`, which no
    /// record possibly someone else's may hide. Of several that hold, the
    /// earliest is the one told.
    fn take_back(&mut self, kept: &Sources<'a>, guarded: &BTreeSet<Sha256>) {
        for (name, withdrawal, origin) in kept.withdrawals() {
            let hash = *withdrawal.withdraws();
            if origin.foreign() && guarded.contains(&hash) {
                self.withdrawals_claimed.entry(hash).or_default().push(name);
                continue;
            }
            let earlier = self
                .withdrawn
                .get(&hash)
                .is_some_and(|held| held.withdrawal.at() <= withdrawal.at());
            if !earlier {
                self.withdrawn.insert(hash, Taken { withdrawal, origin });
            }
        }
    }

    /// Reads which decision each supersedes, a decision's own claim read
    /// only once every claim on it is: one taken back claims nothing, unless
    /// it was itself replaced by one whose claim holds: the last decision of
    /// such a chain stands for every one before it, however many replaced
    /// each other, and one of those coming back because a later one was
    /// replaced too would revive what was decided against twice. The claims are walked rather
    /// than followed by recursion, since how long a chain of records is, is
    /// whoever wrote them's to choose.
    fn supersede(
        &mut self,
        claimants: &BTreeMap<Sha256, Claimant<'a>>,
        guarded: &BTreeSet<Sha256>,
    ) {
        let mut unread: BTreeMap<Sha256, usize> = BTreeMap::new();
        for claimed in claimants.values().filter_map(|one| one.supersedes) {
            let count = unread.entry(claimed).or_default();
            *count = count.saturating_add(1);
        }
        let mut ready: Vec<Sha256> = claimants
            .keys()
            .filter(|hash| !unread.contains_key(*hash))
            .copied()
            .collect();
        while let Some(hash) = ready.pop() {
            let Some(claimant) = claimants.get(&hash) else {
                continue;
            };
            let Some(claimed) = claimant.supersedes else {
                continue;
            };
            let void = self.withdrawn.contains_key(&hash) && !self.superseded.contains_key(&hash);
            match (void, claimant.foreign && guarded.contains(&claimed)) {
                (true, _) => {}
                (false, true) => self
                    .supersessions_claimed
                    .entry(claimed)
                    .or_default()
                    .push(claimant.name),
                (false, false) => {
                    self.superseded.entry(claimed).or_insert(claimant.name);
                }
            }
            if let Some(count) = unread.get_mut(&claimed) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    ready.push(claimed);
                }
            }
        }
    }

    /// Why the decision `name` is hidden, where it is: taken back before
    /// replaced, where it is both.
    pub(crate) fn hides(&self, name: &str) -> Option<Hidden<'a>> {
        let hash = store::record_named(name)?;
        let withdrawn = self.withdrawn.get(&hash).cloned().map(Hidden::Withdrawn);
        withdrawn.or_else(|| self.superseded.get(&hash).copied().map(Hidden::Superseded))
    }

    /// The records possibly someone else's that say they supersede `name`.
    pub(crate) fn supersessions_claimed(&self, name: &str) -> Claimed<'a> {
        named(&self.supersessions_claimed, name)
    }

    /// The records possibly someone else's that say they withdraw `name`.
    pub(crate) fn withdrawals_claimed(&self, name: &str) -> Claimed<'a> {
        named(&self.withdrawals_claimed, name)
    }
}

/// The most records claiming one thing of a decision that are named: a clone
/// can bring thousands, which would push the decision out of an answer held
/// to a budget, and so hide what they may not.
const NAMED: usize = 4;

/// The records possibly someone else's that claim one thing of a decision.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Claimed<'a> {
    /// The first of them, by name.
    pub(crate) named: Vec<&'a str>,
    /// How many more there are.
    pub(crate) more: usize,
}

/// The records held under the record `name`, as many as are named.
fn named<'a>(claimed: &BTreeMap<Sha256, Vec<&'a str>>, name: &str) -> Claimed<'a> {
    let Some(held) = store::record_named(name).and_then(|hash| claimed.get(&hash)) else {
        return Claimed::default();
    };
    Claimed {
        named: held.iter().take(NAMED).copied().collect(),
        more: held.len().saturating_sub(NAMED),
    }
}
