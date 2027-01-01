// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The questions: a decision to record, a part to read, a text to find, a level of the
//! graph or of the structure to read. A key a shape does not hold is refused, so a misspelt
//! one is said rather than passed over.

use serde::{Deserialize, Serialize};

/// A decision to record, as `logos decide` takes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decide {
    /// What was decided, in a sentence.
    pub what: String,
    /// Why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Each choice considered and turned down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turned_down: Vec<String>,
    /// The part it is about, as `logos decide --about` names one: a symbol,
    /// a path, or a path and a line. None records it on what the working
    /// tree changed against the commit checked out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// A rule the decision sets, which code that breaks it breaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The test that holds the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// The file that proves the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
    /// The record this one supersedes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    /// Kept on this machine alone rather than committed with the code.
    #[serde(default, skip_serializing_if = "is_false")]
    pub private: bool,
}

/// A decision to record as `logos serve` takes it: [`Decide`] and who
/// decided, which a program driving an agent knows and the agent does not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServeDecide {
    /// What was decided, in a sentence.
    pub what: String,
    /// Why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Each choice considered and turned down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turned_down: Vec<String>,
    /// The part it is about, as [`Decide::about`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// A rule the decision sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The test that holds the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// The file that proves the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
    /// The record this one supersedes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    /// Kept on this machine alone.
    #[serde(default, skip_serializing_if = "is_false")]
    pub private: bool,
    /// Who decided; an agent of no model or session said where none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<By>,
}

impl ServeDecide {
    /// The decision, and who decided, apart.
    #[must_use]
    pub fn split(self) -> (Decide, Option<By>) {
        let decide = Decide {
            what: self.what,
            why: self.why,
            turned_down: self.turned_down,
            about: self.about,
            rule: self.rule,
            test: self.test,
            proof: self.proof,
            supersedes: self.supersedes,
            private: self.private,
        };
        (decide, self.by)
    }
}

/// A decision to take back with nothing decided in its place: what `logos
/// serve`'s `withdraw` takes. No tool an agent is given takes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Withdraw {
    /// The decision's record: its file's name, its hash, or its first
    /// digits where no other record's name begins with them.
    pub record: String,
    /// Why it is taken back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Who takes it back; an agent of no model or session said where none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<By>,
}

/// A commit made in a session, as the program driving the agent saw it
/// appear: what `logos serve`'s `committed` takes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Committed {
    /// The commit's full name.
    pub commit: String,
    /// The session it was made in, as that program names it.
    pub session: String,
}

/// Who decided, as the one asking says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum By {
    /// A person.
    Person,
    /// An agent, by its model and session where they are known.
    Agent {
        /// The model's id.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The session's id.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
    },
}

/// A part to read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// The part, as a symbol or a path from the repository's root; the
    /// root where none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// The most tokens the answer may take; see [`crate::budget`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<u32>,
}

/// A text to find, in the names of the parts and in what the decisions
/// say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Find {
    /// The text, looked for as it is written, its letters' case aside.
    pub text: String,
    /// The most tokens the answer may take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<u32>,
}

/// A level of the graph to read: the parts directly under a part and the
/// links between them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    /// The part whose children are read, as [`Node::part`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// The most tokens the answer may take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<u32>,
}

/// A level of what the repository is made of to read: its components, above
/// its files and folders, and the uses between them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    /// The component whose inside is read, by the names of the components
    /// it is in from the top down and its own last; the top where empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at: Vec<String>,
    /// The most tokens the answer may take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<u32>,
}

/// A file whose marks to read: the lines of each part of it a decision
/// stands on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marks {
    /// The file, from the repository's root.
    pub path: String,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if hands the field by reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}
