// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A decision taken back with nothing decided in its place: which record is
//! withdrawn, who withdrew it, when, and why where they said.

use crate::decision::{Author, WHY};
use crate::ids::{CommitId, Sha256};
use crate::text::{Text, TextError};
use crate::time::Timestamp;

/// A decision taken back. It decides nothing itself, so it is about no part
/// of its own: the decision it names says what it was about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawal {
    withdraws: Sha256,
    why: Option<Text>,
    author: Author,
    at: Timestamp,
    commit: Option<CommitId>,
}

impl Withdrawal {
    /// The record named `withdraws` taken back by `author` at `at`, with
    /// `commit` checked out, for the reason `why`, within [`WHY`].
    pub fn new(
        withdraws: Sha256,
        why: Option<String>,
        author: Author,
        at: Timestamp,
        commit: Option<CommitId>,
    ) -> Result<Self, TextError> {
        Ok(Self {
            withdraws,
            why: why.map(|why| Text::new(why, WHY)).transpose()?,
            author,
            at,
            commit,
        })
    }

    /// The record of the decision taken back.
    #[must_use]
    pub const fn withdraws(&self) -> &Sha256 {
        &self.withdraws
    }

    /// Why, where whoever withdrew it said.
    #[must_use]
    pub const fn why(&self) -> Option<&Text> {
        self.why.as_ref()
    }

    /// Who withdrew it.
    #[must_use]
    pub const fn author(&self) -> &Author {
        &self.author
    }

    /// When.
    #[must_use]
    pub const fn at(&self) -> Timestamp {
        self.at
    }

    /// The commit checked out, where one was.
    #[must_use]
    pub const fn commit(&self) -> Option<&CommitId> {
        self.commit.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::Withdrawal;
    use crate::decision::{Author, WHY};
    use crate::ids::Sha256;
    use crate::text::TextError;
    use crate::time::Timestamp;

    fn withdrawn(why: Option<&str>) -> Result<Withdrawal, TextError> {
        Withdrawal::new(
            Sha256::from_bytes([7; 32]),
            why.map(ToOwned::to_owned),
            Author::Person,
            Timestamp::from_millis(1_797_000_000_000),
            None,
        )
    }

    #[test]
    fn the_reason_is_optional_and_held_to_the_bound_of_a_decisions() {
        assert!(withdrawn(None).is_ok_and(|taken| taken.why().is_none()));
        assert!(withdrawn(Some("It no longer holds.\nThe arena is gone.")).is_ok());
        assert_eq!(withdrawn(Some(" ")), Err(TextError::Blank));
        assert_eq!(
            withdrawn(Some(&"a".repeat(8 * 1024 + 1))),
            Err(TextError::TooLong(WHY))
        );
    }
}
