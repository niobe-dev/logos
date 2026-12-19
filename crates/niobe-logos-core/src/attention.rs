// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The tokens spent on the parts of the code, per model.
//!
//! A model's tokens are measured for a session, not for a part: what a part
//! is given is a share of them, by a rule that says how they were shared, and
//! that rule is part of the figure. What no rule tied to a part stays in the
//! repository's ledger, so each model's measured total is what was shared out
//! plus what was not, to the token.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::ids::ModelId;
use crate::label::Label;
use crate::node::Total;

/// Tokens of the four kinds a model is billed for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Input tokens read fresh.
    pub input: u64,
    /// Output tokens written.
    pub output: u64,
    /// Input tokens written to the cache.
    pub cache_write: u64,
    /// Input tokens read from the cache.
    pub cache_read: u64,
}

impl Tokens {
    /// The four kinds in one count.
    #[must_use]
    pub const fn sum(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_write)
            .saturating_add(self.cache_read)
    }

    /// These tokens shared out by `weights`, each kind by largest remainder
    /// so the shares add up to it exactly; `None` where the weights give
    /// nothing to share by.
    #[must_use]
    pub fn apportion(&self, weights: &[u64]) -> Option<Vec<Self>> {
        let input = apportion(self.input, weights)?;
        let output = apportion(self.output, weights)?;
        let cache_write = apportion(self.cache_write, weights)?;
        let cache_read = apportion(self.cache_read, weights)?;
        Some(
            input
                .into_iter()
                .zip(output)
                .zip(cache_write.into_iter().zip(cache_read))
                .map(|((input, output), (cache_write, cache_read))| Self {
                    input,
                    output,
                    cache_write,
                    cache_read,
                })
                .collect(),
        )
    }

    /// Each kind less `other`'s, or `None` where `other` holds more of any.
    fn less(&self, other: &Self) -> Option<Self> {
        Some(Self {
            input: self.input.checked_sub(other.input)?,
            output: self.output.checked_sub(other.output)?,
            cache_write: self.cache_write.checked_sub(other.cache_write)?,
            cache_read: self.cache_read.checked_sub(other.cache_read)?,
        })
    }
}

impl Total for Tokens {
    fn add(&mut self, other: &Self) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
    }
}

/// `total` shared out in proportion to `weights` by largest remainder: each
/// share the whole part of its proportion, and the tokens left over given one
/// each to the largest fractional parts, the earlier first where two are
/// equal. The shares add up to `total` exactly, and a weight of zero gets
/// nothing. `None` where the weights are empty or all zero, since there is
/// then nothing to share by.
#[must_use]
pub fn apportion(total: u64, weights: &[u64]) -> Option<Vec<u64>> {
    let whole: u128 = weights.iter().map(|&weight| u128::from(weight)).sum();
    if whole == 0 {
        return None;
    }
    let total = u128::from(total);
    let mut shares = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    for (at, &weight) in weights.iter().enumerate() {
        // Below 2^128: a u64 total times a u64 weight.
        let product = total * u128::from(weight);
        shares.push(product / whole);
        remainders.push((product % whole, at));
    }
    let given: u128 = shares.iter().sum();
    // Fewer than `weights.len()`, since each share fell short by under one.
    let left = usize::try_from(total - given).ok()?;
    remainders.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, at) in remainders.iter().take(left) {
        shares[at] += 1;
    }
    shares
        .into_iter()
        .map(|share| u64::try_from(share).ok())
        .collect()
}

/// The tokens a part was given, per model, and the rules that shared them.
///
/// A figure with tokens cannot be built without a rule: [`Attention::shared`]
/// takes one, and adding two figures keeps both figures' rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attention {
    per_model: BTreeMap<ModelId, Tokens>,
    rules: BTreeSet<Label>,
}

impl Attention {
    /// Tokens per model, given a part by the rule named.
    #[must_use]
    pub fn shared(rule: Label, per_model: BTreeMap<ModelId, Tokens>) -> Self {
        Self {
            per_model,
            rules: BTreeSet::from([rule]),
        }
    }

    /// The tokens of `model`, where it was given any.
    #[must_use]
    pub fn get(&self, model: &ModelId) -> Option<&Tokens> {
        self.per_model.get(model)
    }

    /// Each model and its tokens, in the order of the models.
    pub fn iter(&self) -> impl Iterator<Item = (&ModelId, &Tokens)> {
        self.per_model.iter()
    }

    /// Every model's tokens together.
    #[must_use]
    pub fn total(&self) -> Tokens {
        let mut total = Tokens::default();
        self.per_model.values().for_each(|tokens| total.add(tokens));
        total
    }

    /// The rules that shared these tokens; empty only where there are none.
    #[must_use]
    pub const fn rules(&self) -> &BTreeSet<Label> {
        &self.rules
    }
}

impl Total for Attention {
    fn add(&mut self, other: &Self) {
        for (model, tokens) in &other.per_model {
            self.per_model.entry(model.clone()).or_default().add(tokens);
        }
        self.rules.extend(other.rules.iter().cloned());
    }
}

/// A model's tokens in the ledger: what was measured, and what of it no rule
/// tied to a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// What the model was measured spending.
    pub measured: Tokens,
    /// What of that no part was given.
    pub untied: Tokens,
}

/// The repository's tokens per model: each model's measured total, and what
/// of it was not tied to code, which is the total less what was shared out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    per_model: BTreeMap<ModelId, Entry>,
}

impl Ledger {
    /// The ledger of `measured`, of which `shared` was given to parts. A
    /// model shared out but never measured, or shared out more than it was
    /// measured spending, is refused: shares come out of what was measured.
    pub fn settle(
        measured: BTreeMap<ModelId, Tokens>,
        shared: &Attention,
    ) -> Result<Self, LedgerError> {
        if let Some((model, _)) = shared
            .iter()
            .find(|(model, _)| !measured.contains_key(model))
        {
            return Err(LedgerError::NotMeasured(model.clone()));
        }
        let mut per_model = BTreeMap::new();
        for (model, measured) in measured {
            let given = shared.get(&model).copied().unwrap_or_default();
            let Some(untied) = measured.less(&given) else {
                return Err(LedgerError::Overshared(model));
            };
            per_model.insert(model, Entry { measured, untied });
        }
        Ok(Self { per_model })
    }

    /// The entry of `model`, where it was measured.
    #[must_use]
    pub fn get(&self, model: &ModelId) -> Option<&Entry> {
        self.per_model.get(model)
    }

    /// Each model and its entry, in the order of the models.
    pub fn iter(&self) -> impl Iterator<Item = (&ModelId, &Entry)> {
        self.per_model.iter()
    }
}

/// Why shares could not be settled against what was measured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerError {
    /// A model was shared out but never measured.
    NotMeasured(ModelId),
    /// A model was shared out more of some kind than it was measured
    /// spending.
    Overshared(ModelId),
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMeasured(model) => {
                write!(f, "{} was shared out but never measured", model.as_str())
            }
            Self::Overshared(model) => {
                write!(f, "{} was shared out more than it spent", model.as_str())
            }
        }
    }
}

impl std::error::Error for LedgerError {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Attention, Entry, Ledger, LedgerError, Tokens, apportion};
    use crate::ids::ModelId;
    use crate::label::Label;
    use crate::node::Total;

    fn model(id: &str) -> ModelId {
        ModelId::new(id).expect("a plain model id")
    }

    fn rule(name: &str) -> Label {
        Label::new(name).expect("a plain label")
    }

    const fn tokens(input: u64, output: u64, cache_write: u64, cache_read: u64) -> Tokens {
        Tokens {
            input,
            output,
            cache_write,
            cache_read,
        }
    }

    #[test]
    fn shares_go_to_the_largest_remainders_and_add_up_to_the_total() {
        assert_eq!(apportion(10, &[1, 1, 1]), Some(vec![4, 3, 3]));
        assert_eq!(apportion(10, &[2, 1, 1]), Some(vec![5, 3, 2]));
        assert_eq!(apportion(7, &[0, 5, 0, 2]), Some(vec![0, 5, 0, 2]));
        assert_eq!(apportion(1, &[0, 3, 3]), Some(vec![0, 1, 0]));
        assert_eq!(apportion(0, &[4, 1]), Some(vec![0, 0]));
        assert_eq!(apportion(5, &[]), None);
        assert_eq!(apportion(5, &[0, 0]), None);
    }

    #[test]
    fn shares_of_the_largest_figures_neither_overflow_nor_lose_a_token() {
        let shares = apportion(u64::MAX, &[u64::MAX, u64::MAX, 1]).expect("weights to share by");
        assert_eq!(
            shares.iter().map(|&s| u128::from(s)).sum::<u128>(),
            u128::from(u64::MAX)
        );
        let half = u64::MAX / 2;
        assert_eq!(
            shares,
            [half, half, 1],
            "a weight of one holds the largest remainder"
        );
    }

    #[test]
    fn over_random_weights_every_share_is_within_a_token_of_its_proportion() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..500 {
            let total = match next() % 4 {
                0 => u64::MAX - next() % 10,
                _ => next() % 100_000,
            };
            let count = usize::try_from(next() % 12).expect("small") + 1;
            let weights: Vec<u64> = (0..count)
                .map(|_| match next() % 5 {
                    0 => 0,
                    1 => u64::MAX - next() % 10,
                    _ => next() % 1_000,
                })
                .collect();
            let whole: u128 = weights.iter().map(|&w| u128::from(w)).sum();
            let Some(shares) = apportion(total, &weights) else {
                assert_eq!(whole, 0);
                continue;
            };
            assert_eq!(shares.len(), weights.len());
            let sum: u128 = shares.iter().map(|&s| u128::from(s)).sum();
            assert_eq!(sum, u128::from(total));
            for (&share, &weight) in shares.iter().zip(&weights) {
                let exact_floor = u128::from(total) * u128::from(weight) / whole;
                let share = u128::from(share);
                assert!(
                    share == exact_floor || share == exact_floor + 1,
                    "{weights:?}"
                );
                if weight == 0 {
                    assert_eq!(share, 0);
                }
            }
        }
    }

    #[test]
    fn tokens_add_saturating_and_share_out_kind_by_kind() {
        let mut spent = tokens(10, 3, u64::MAX, 1);
        spent.add(&tokens(1, 1, 1, 1));
        assert_eq!(spent, tokens(11, 4, u64::MAX, 2));
        assert_eq!(tokens(1, 2, 3, 4).sum(), 10);
        assert_eq!(tokens(u64::MAX, 1, 0, 0).sum(), u64::MAX);
        assert_eq!(
            tokens(10, 3, 0, 7).apportion(&[1, 1]),
            Some(vec![tokens(5, 2, 0, 4), tokens(5, 1, 0, 3)])
        );
        assert_eq!(tokens(10, 3, 0, 7).apportion(&[0]), None);
    }

    #[test]
    fn attention_keeps_its_rule_and_adding_keeps_every_rule() {
        let opus = model("claude-opus-5-5");
        let haiku = model("claude-haiku-5-5");
        let mut given = Attention::shared(
            rule("by-lines-changed"),
            BTreeMap::from([(opus.clone(), tokens(10, 2, 0, 5))]),
        );
        given.add(&Attention::shared(
            rule("by-files-read"),
            BTreeMap::from([
                (opus.clone(), tokens(1, 1, 1, 1)),
                (haiku.clone(), tokens(4, 0, 0, 0)),
            ]),
        ));
        assert_eq!(given.get(&opus), Some(&tokens(11, 3, 1, 6)));
        assert_eq!(given.get(&haiku), Some(&tokens(4, 0, 0, 0)));
        assert_eq!(given.total(), tokens(15, 3, 1, 6));
        let rules: Vec<_> = given.rules().iter().map(Label::as_str).collect();
        assert_eq!(rules, ["by-files-read", "by-lines-changed"]);
        let nothing = Attention::default();
        assert!(nothing.rules().is_empty());
        assert_eq!(nothing.iter().count(), 0);
    }

    #[test]
    fn the_ledger_holds_what_no_part_was_given_so_shared_and_untied_make_the_total() {
        let opus = model("claude-opus-5-5");
        let haiku = model("claude-haiku-5-5");
        let measured = BTreeMap::from([
            (opus.clone(), tokens(100, 20, 10, 50)),
            (haiku.clone(), tokens(7, 7, 7, 7)),
        ]);
        let shared = Attention::shared(
            rule("by-lines-changed"),
            BTreeMap::from([(opus.clone(), tokens(60, 20, 0, 49))]),
        );
        let ledger = Ledger::settle(measured, &shared).expect("shares within what was measured");
        assert_eq!(
            ledger.get(&opus),
            Some(&Entry {
                measured: tokens(100, 20, 10, 50),
                untied: tokens(40, 0, 10, 1),
            })
        );
        assert_eq!(
            ledger.get(&haiku),
            Some(&Entry {
                measured: tokens(7, 7, 7, 7),
                untied: tokens(7, 7, 7, 7),
            })
        );
        assert_eq!(ledger.iter().count(), 2);
    }

    #[test]
    fn shares_beyond_what_was_measured_are_refused() {
        let opus = model("claude-opus-5-5");
        let haiku = model("claude-haiku-5-5");
        let measured = BTreeMap::from([(opus.clone(), tokens(10, 10, 10, 10))]);
        let too_much = Attention::shared(
            rule("by-lines-changed"),
            BTreeMap::from([(opus.clone(), tokens(10, 11, 0, 0))]),
        );
        assert_eq!(
            Ledger::settle(measured.clone(), &too_much),
            Err(LedgerError::Overshared(opus))
        );
        let unmeasured = Attention::shared(
            rule("by-lines-changed"),
            BTreeMap::from([(haiku.clone(), tokens(1, 0, 0, 0))]),
        );
        assert_eq!(
            Ledger::settle(measured, &unmeasured),
            Err(LedgerError::NotMeasured(haiku))
        );
    }
}
