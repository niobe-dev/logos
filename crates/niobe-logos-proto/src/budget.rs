// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The tokens an answer may take.
//!
//! A model's tokenizer is the model's own and none is bundled here, so a
//! token is counted as four bytes of the answer's JSON, rounded up: about
//! what an English text or a path takes, and an answer of code names and
//! counts is read by every tokenizer at no fewer bytes a token than that.
//! The rule is stated in every answer ([`Budget::counted_as`]) so that a
//! client that counts otherwise knows what the figure is.

use serde::{Deserialize, Serialize};

/// The budget where none is asked for.
pub const DEFAULT: u32 = 2_000;

/// The least budget an answer is given, whatever is asked: enough for the
/// part itself and what it left out.
pub const LEAST: u32 = 200;

/// The most budget an answer is given, whatever is asked.
pub const MOST: u32 = 20_000;

/// How a token is counted, in the words every answer carries.
pub const COUNTED_AS: &str = "a token for every 4 bytes of JSON, rounded up";

/// The budget an answer kept to, as it reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    /// The most tokens the answer's entries could take.
    pub tokens: u32,
    /// The tokens its entries took.
    pub used: u32,
    /// How a token was counted.
    pub counted_as: String,
}

/// A budget being spent, entry by entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spend {
    tokens: u32,
    used: u32,
}

impl Spend {
    /// A budget of `asked` tokens, [`DEFAULT`] where none, held between
    /// [`LEAST`] and [`MOST`].
    #[must_use]
    pub fn new(asked: Option<u32>) -> Self {
        Self {
            tokens: asked.unwrap_or(DEFAULT).clamp(LEAST, MOST),
            used: 0,
        }
    }

    /// Spends what `entry` takes, where the budget has it left; says
    /// whether it did. An entry refused leaves the budget as it was, so a
    /// smaller one after it may still fit.
    pub fn take<T: Serialize>(&mut self, entry: &T) -> bool {
        self.take_below(entry, u32::MAX)
    }

    /// Spends what `entry` takes where that leaves no more than `ceiling`
    /// tokens spent, nor more than the budget; says whether it did.
    pub fn take_below<T: Serialize>(&mut self, entry: &T, ceiling: u32) -> bool {
        let cost = tokens(entry);
        match self.used.checked_add(cost) {
            Some(used) if used <= self.tokens.min(ceiling) => {
                self.used = used;
                true
            }
            Some(_) | None => false,
        }
    }

    /// Takes the entries of `all` in order while each fits as
    /// [`Spend::take_below`] says, and hands back those taken and the rest,
    /// the first refused among them: a list is cut at a point, never
    /// thinned, so what is listed is a prefix of what was ordered.
    pub fn fill_below<T: Serialize>(&mut self, all: Vec<T>, ceiling: u32) -> (Vec<T>, Vec<T>) {
        let mut taken = Vec::new();
        let mut rest = all.into_iter();
        for one in rest.by_ref() {
            if !self.take_below(&one, ceiling) {
                let mut left = vec![one];
                left.extend(rest);
                return (taken, left);
            }
            taken.push(one);
        }
        (taken, Vec::new())
    }

    /// Takes the entries of `all` in order while the budget has room, as
    /// [`Spend::fill_below`] with no ceiling of its own.
    pub fn fill<T: Serialize>(&mut self, all: Vec<T>) -> (Vec<T>, Vec<T>) {
        self.fill_below(all, u32::MAX)
    }

    /// The most tokens the answer's entries may take.
    #[must_use]
    pub const fn tokens(&self) -> u32 {
        self.tokens
    }

    /// What was spent, as an answer reports it.
    #[must_use]
    pub fn budget(&self) -> Budget {
        Budget {
            tokens: self.tokens,
            used: self.used,
            counted_as: COUNTED_AS.to_owned(),
        }
    }
}

/// The tokens `entry` takes as JSON: its bytes over four, rounded up. An
/// entry that cannot be written as JSON takes the whole of any budget.
#[must_use]
pub fn tokens<T: Serialize>(entry: &T) -> u32 {
    serde_json::to_vec(entry).map_or(u32::MAX, |bytes| {
        u32::try_from(bytes.len().div_ceil(4)).unwrap_or(u32::MAX)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_four_bytes_of_json_rounded_up() {
        assert_eq!(tokens(&"ab"), 1, "\"ab\" is four bytes");
        assert_eq!(tokens(&"abc"), 2, "\"abc\" is five bytes");
        assert_eq!(tokens(&0_u8), 1);
    }

    #[test]
    fn an_entry_past_what_is_left_is_refused_and_a_smaller_one_still_fits() {
        let mut spend = Spend::new(Some(LEAST));
        let large = "x".repeat(4 * usize::try_from(LEAST).unwrap_or(0));
        assert!(!spend.take(&large), "past the whole budget");
        assert!(spend.take(&"small"));
        assert_eq!(spend.budget().used, 2);
    }

    #[test]
    fn a_list_is_cut_at_the_first_entry_past_its_ceiling_and_the_rest_handed_back() {
        let mut spend = Spend::new(Some(LEAST));
        let (taken, rest) = spend.fill_below(vec!["ab", "ab", "a much longer entry", "ab"], 2);
        assert_eq!(taken, ["ab", "ab"]);
        assert_eq!(rest, ["a much longer entry", "ab"], "cut, never thinned");
        let (taken, rest) = spend.fill(rest);
        assert_eq!(taken, ["a much longer entry", "ab"]);
        assert!(rest.is_empty());
        assert_eq!(spend.budget().used, 2 + 6 + 1);
    }

    #[test]
    fn a_budget_asked_is_held_between_the_least_and_the_most() {
        assert_eq!(Spend::new(None).budget().tokens, DEFAULT);
        assert_eq!(Spend::new(Some(1)).budget().tokens, LEAST);
        assert_eq!(Spend::new(Some(u32::MAX)).budget().tokens, MOST);
        assert_eq!(Spend::new(Some(5_000)).budget().tokens, 5_000);
    }
}
