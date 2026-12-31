// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The vocabulary Logos speaks.
//!
//! Every other crate of the workspace states what it knows about a codebase
//! in these terms, and this crate names none of them, so that a parser's, a
//! store's or a protocol's own types cannot become what a fact is.
//!
//! Every type here that holds something from outside is built through a
//! constructor that refuses what it cannot hold, so a value that exists is a
//! valid one.

pub mod anchor;
pub mod attention;
pub mod decision;
pub mod fact;
pub mod ids;
pub mod label;
pub mod link;
pub mod node;
pub mod non_empty;
pub mod path;
pub mod printable;
pub mod provenance;
pub mod sha256;
pub mod symbol;
pub mod text;
pub mod time;
pub mod withdrawal;
pub mod work;

pub use anchor::{Anchor, Freshness, Part, Seen};
pub use attention::{Attention, Ledger, Tokens, apportion};
pub use decision::{About, Author, Decision, Draft, HeldBy, Rule};
pub use fact::{Fact, Namespace, Scalar, Value};
pub use ids::{CommitId, ModelId, SessionId, Sha256};
pub use label::Label;
pub use link::{Known, Link, LinkKind, Route, Use};
pub use node::{Node, NodeId, NodeKind, Total, Tree};
pub use non_empty::NonEmpty;
pub use path::RepoPath;
pub use provenance::Provenance;
pub use symbol::Symbol;
pub use text::{Bound, Text};
pub use time::Timestamp;
pub use withdrawal::Withdrawal;
pub use work::{Changes, CodeChanges, WorkType};
