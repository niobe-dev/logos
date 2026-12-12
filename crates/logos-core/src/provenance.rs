// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Where a fact about a codebase came from.

/// Where a fact came from, which is how far its reader may lean on it.
///
/// A fact carries exactly one, set where the fact is made and shown wherever
/// the fact is: a claim an agent wrote down is never handed to a reader as
/// though it had been read off the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provenance {
    /// Read off the code itself: a symbol, a parameter and its type, a
    /// reference from one symbol to another. Made again from the code
    /// whenever the code changes, and never written by an agent or a person.
    Derived,
    /// Read off a record of something that happened: the commit that changed
    /// a symbol, the session a commit was made in. What happened does not
    /// change, so neither does the fact.
    Recorded,
    /// Claimed by an agent or a person: a decision, an invariant, a trap. It
    /// was true of the code it was made about, as far as its author knew, and
    /// says nothing of code that has changed since.
    Asserted,
}

impl Provenance {
    /// The word a fact of this provenance is shown with, to a person and to
    /// an agent alike.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Derived => "derived",
            Self::Recorded => "recorded",
            Self::Asserted => "asserted",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Provenance;

    #[test]
    fn each_provenance_is_shown_with_a_word_of_its_own() {
        assert_eq!(Provenance::Derived.label(), "derived");
        assert_eq!(Provenance::Recorded.label(), "recorded");
        assert_eq!(Provenance::Asserted.label(), "asserted");
    }
}
