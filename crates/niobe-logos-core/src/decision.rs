// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A decision made about the code: what was decided, why, what was turned
//! down, the part it is about, and who made it.
//!
//! A decision is the decider's own account, never a fact Logos checked. A
//! person who made one is not named in it: who added a record, and when it
//! was committed, is git's to say.

use std::fmt;

use crate::anchor::Anchor;
use crate::ids::{CommitId, ModelId, SessionId, Sha256};
use crate::non_empty::NonEmpty;
use crate::path::RepoPath;
use crate::text::{Bound, Text, TextError};
use crate::time::Timestamp;

/// What was decided: one sentence of at most this many characters.
pub const WHAT: Bound = Bound::Line(300);

/// Why: at most this many bytes, over as many lines as it needs.
pub const WHY: Bound = Bound::Lines(8 * 1024);

/// Each option turned down, and a rule's words: one sentence of at most
/// this many characters.
pub const SENTENCE: Bound = Bound::Line(300);

/// A test's name: at most this many characters, on one line.
pub const TEST_NAME: Bound = Bound::Line(300);

/// At most this many options turned down.
pub const TURNED_DOWN: usize = 8;

/// The part a decision is about, and how that was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum About {
    /// The part the decider named.
    Named(Anchor),
    /// Nothing was named, so the parts the uncommitted change touched.
    Diff(NonEmpty<Anchor>),
    /// Nothing was named and nothing was changed, so the whole repository.
    Root,
}

impl About {
    /// How the part was found, as a record writes it: `named`, `diff` or
    /// `root`.
    #[must_use]
    pub const fn how(&self) -> &'static str {
        match self {
            Self::Named(_) => "named",
            Self::Diff(_) => "diff",
            Self::Root => "root",
        }
    }
}

/// Who made a decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Author {
    /// An agent, with the model and session a harness passed, where it
    /// passed them.
    Agent {
        /// The model that decided.
        model: Option<ModelId>,
        /// The session it decided in.
        session: Option<SessionId>,
    },
    /// A person, never named here.
    Person,
}

/// A test's name, as the harness that runs it names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestName(Text);

impl TestName {
    /// A test's name, within [`TEST_NAME`].
    pub fn new(name: &str) -> Result<Self, TextError> {
        Text::new(name, TEST_NAME).map(Self)
    }

    /// The name as given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// What holds a rule a decision set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldBy {
    /// Nothing: the rule is only written down.
    Nothing,
    /// A test, by its name.
    Test(TestName),
    /// A proof, by the path of its report.
    Proof(RepoPath),
}

/// A rule a decision set, and what holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    text: Text,
    held_by: HeldBy,
}

impl Rule {
    /// A rule in one sentence, within [`SENTENCE`].
    pub fn new(text: &str, held_by: HeldBy) -> Result<Self, TextError> {
        Ok(Self {
            text: Text::new(text, SENTENCE)?,
            held_by,
        })
    }

    /// The rule's words.
    #[must_use]
    pub const fn text(&self) -> &Text {
        &self.text
    }

    /// What holds it.
    #[must_use]
    pub const fn held_by(&self) -> &HeldBy {
        &self.held_by
    }
}

/// A decision as it is handed in, before its words are checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// What was decided.
    pub what: String,
    /// Why, where the decider said.
    pub why: Option<String>,
    /// The options turned down.
    pub turned_down: Vec<String>,
    /// The part it is about.
    pub about: About,
    /// Who decided.
    pub author: Author,
    /// When.
    pub at: Timestamp,
    /// The commit checked out, where one was: none before the first, and
    /// none where there is no repository.
    pub commit: Option<CommitId>,
    /// A rule it set.
    pub rule: Option<Rule>,
    /// The record of the decision it replaces.
    pub supersedes: Option<Sha256>,
}

/// A decision whose words held to their bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    what: Text,
    why: Option<Text>,
    turned_down: Vec<Text>,
    about: About,
    author: Author,
    at: Timestamp,
    commit: Option<CommitId>,
    rule: Option<Rule>,
    supersedes: Option<Sha256>,
}

impl Decision {
    /// The decision `draft` holds, or which of its words broke a bound.
    pub fn new(draft: Draft) -> Result<Self, DecisionError> {
        let what = Text::new(draft.what, WHAT).map_err(DecisionError::What)?;
        let why = draft
            .why
            .map(|why| Text::new(why, WHY))
            .transpose()
            .map_err(DecisionError::Why)?;
        if draft.turned_down.len() > TURNED_DOWN {
            return Err(DecisionError::TooManyTurnedDown);
        }
        let turned_down = draft
            .turned_down
            .into_iter()
            .enumerate()
            .map(|(at, option)| {
                Text::new(option, SENTENCE).map_err(|error| DecisionError::TurnedDown { at, error })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            what,
            why,
            turned_down,
            about: draft.about,
            author: draft.author,
            at: draft.at,
            commit: draft.commit,
            rule: draft.rule,
            supersedes: draft.supersedes,
        })
    }

    /// What was decided, in one sentence.
    #[must_use]
    pub const fn what(&self) -> &Text {
        &self.what
    }

    /// Why, where the decider said.
    #[must_use]
    pub const fn why(&self) -> Option<&Text> {
        self.why.as_ref()
    }

    /// The options turned down, in the order given.
    #[must_use]
    pub fn turned_down(&self) -> &[Text] {
        &self.turned_down
    }

    /// The part it is about.
    #[must_use]
    pub const fn about(&self) -> &About {
        &self.about
    }

    /// Who decided.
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

    /// The rule it set, where it set one.
    #[must_use]
    pub const fn rule(&self) -> Option<&Rule> {
        self.rule.as_ref()
    }

    /// The record of the decision it replaces, where it replaces one.
    #[must_use]
    pub const fn supersedes(&self) -> Option<&Sha256> {
        self.supersedes.as_ref()
    }
}

/// Which words of a decision broke their bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionError {
    /// What was decided.
    What(TextError),
    /// Why.
    Why(TextError),
    /// The option turned down at this place, from zero.
    TurnedDown {
        /// Its place.
        at: usize,
        /// What was wrong with it.
        error: TextError,
    },
    /// More options turned down than [`TURNED_DOWN`].
    TooManyTurnedDown,
}

impl fmt::Display for DecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::What(error) => write!(f, "what was decided: {error:?}"),
            Self::Why(error) => write!(f, "why it was decided: {error:?}"),
            Self::TurnedDown { at, error } => {
                write!(f, "option turned down {}: {error:?}", at.saturating_add(1))
            }
            Self::TooManyTurnedDown => {
                write!(f, "more than {TURNED_DOWN} options turned down")
            }
        }
    }
}

impl std::error::Error for DecisionError {}

#[cfg(test)]
mod tests {
    use super::{
        About, Author, Decision, DecisionError, Draft, HeldBy, Rule, TURNED_DOWN, TestName,
    };
    use crate::anchor::{Anchor, Part};
    use crate::ids::{CommitId, ModelId, Sha256};
    use crate::node::NodeId;
    use crate::non_empty::NonEmpty;
    use crate::path::RepoPath;
    use crate::symbol::Symbol;
    use crate::text::{Bound, TextError};
    use crate::time::Timestamp;

    fn commit() -> CommitId {
        CommitId::new(&"cd".repeat(20)).expect("forty hex digits")
    }

    fn anchor() -> Anchor {
        let node = NodeId::from(Symbol::parse("cargo example . header/read().").expect("a symbol"));
        Anchor::new(
            node,
            Part::Item {
                signature: Sha256::from_bytes([7; 32]),
                body: None,
            },
            Some(commit()),
        )
        .expect("a function has a body")
    }

    fn draft() -> Draft {
        Draft {
            what: "Refuse a header longer than 4 KiB.".to_owned(),
            why: Some("A header is read whole.\nA longer one is a mistake.".to_owned()),
            turned_down: vec!["Cut the header at 4 KiB.".to_owned()],
            about: About::Named(anchor()),
            author: Author::Agent {
                model: Some(ModelId::new("claude-opus-5-5").expect("a model id")),
                session: None,
            },
            at: Timestamp::from_millis(1_797_000_000_000),
            commit: Some(commit()),
            rule: Some(
                Rule::new(
                    "A header longer than 4 KiB is refused.",
                    HeldBy::Test(
                        TestName::new("a_header_past_its_bound_is_refused").expect("a name"),
                    ),
                )
                .expect("a rule in one sentence"),
            ),
            supersedes: None,
        }
    }

    #[test]
    fn a_draft_within_its_bounds_is_a_decision_that_reads_back_as_given() {
        let decision = Decision::new(draft()).expect("every word within its bound");
        assert_eq!(
            decision.what().as_str(),
            "Refuse a header longer than 4 KiB."
        );
        assert_eq!(
            decision.why().map(|why| why.as_str()),
            Some("A header is read whole.\nA longer one is a mistake.")
        );
        assert_eq!(decision.turned_down().len(), 1);
        assert_eq!(decision.about().how(), "named");
        assert_eq!(decision.at(), Timestamp::from_millis(1_797_000_000_000));
        assert_eq!(
            decision.rule().map(|rule| rule.text().as_str()),
            Some("A header longer than 4 KiB is refused.")
        );
        assert!(decision.supersedes().is_none());
        let unsaid = Decision::new(Draft {
            why: None,
            turned_down: Vec::new(),
            author: Author::Person,
            rule: None,
            about: About::Root,
            ..draft()
        })
        .expect("why, options and a rule are each optional");
        assert!(unsaid.why().is_none());
        assert_eq!(unsaid.about().how(), "root");
    }

    #[test]
    fn what_was_decided_is_one_sentence_of_at_most_three_hundred_characters() {
        let at = |what: String| Decision::new(Draft { what, ..draft() }).err();
        assert_eq!(at("é".repeat(300)), None);
        assert_eq!(
            at("é".repeat(301)),
            Some(DecisionError::What(TextError::TooLong(Bound::Line(300))))
        );
        assert_eq!(
            at("  ".to_owned()),
            Some(DecisionError::What(TextError::Blank))
        );
        assert!(matches!(
            at("two\nlines".to_owned()),
            Some(DecisionError::What(TextError::LineBreak { .. }))
        ));
    }

    #[test]
    fn why_runs_over_lines_up_to_eight_kibibytes() {
        let at = |why: String| {
            Decision::new(Draft {
                why: Some(why),
                ..draft()
            })
            .err()
        };
        assert_eq!(at(format!("{}\n", "a".repeat(8 * 1024 - 1))), None);
        assert_eq!(
            at("a".repeat(8 * 1024 + 1)),
            Some(DecisionError::Why(TextError::TooLong(Bound::Lines(
                8 * 1024
            ))))
        );
        assert_eq!(
            at(String::new()),
            Some(DecisionError::Why(TextError::Blank))
        );
    }

    #[test]
    fn at_most_eight_options_are_turned_down_each_in_one_sentence() {
        let at = |turned_down: Vec<String>| {
            Decision::new(Draft {
                turned_down,
                ..draft()
            })
            .err()
        };
        assert_eq!(at(vec!["No.".to_owned(); TURNED_DOWN]), None);
        assert_eq!(
            at(vec!["No.".to_owned(); TURNED_DOWN + 1]),
            Some(DecisionError::TooManyTurnedDown)
        );
        assert_eq!(
            at(vec!["No.".to_owned(), "x".repeat(301)]),
            Some(DecisionError::TurnedDown {
                at: 1,
                error: TextError::TooLong(Bound::Line(300))
            })
        );
    }

    #[test]
    fn a_rule_is_one_sentence_held_by_nothing_a_test_or_a_proof() {
        assert!(Rule::new("Shares add up.", HeldBy::Nothing).is_ok());
        let report = RepoPath::new("proofs/shares.txt").expect("a plain path");
        assert!(Rule::new("Shares add up.", HeldBy::Proof(report)).is_ok());
        assert_eq!(
            Rule::new("x".repeat(301).as_str(), HeldBy::Nothing),
            Err(TextError::TooLong(Bound::Line(300)))
        );
        assert_eq!(Rule::new("", HeldBy::Nothing), Err(TextError::Blank));
        assert_eq!(
            TestName::new(&"t".repeat(301)).err(),
            Some(TextError::TooLong(Bound::Line(300)))
        );
    }

    #[test]
    fn a_decision_says_how_the_part_it_is_about_was_found() {
        let diff = About::Diff(NonEmpty::one(anchor()));
        assert_eq!(diff.how(), "diff");
        assert_eq!(About::Named(anchor()).how(), "named");
        assert_eq!(About::Root.how(), "root");
    }
}
