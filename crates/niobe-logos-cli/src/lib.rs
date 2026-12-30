// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What the `logos` binary does, apart from reading its arguments: where
//! the index is kept, indexing a repository into it, where a decision lands,
//! how the parts it holds stand now, what the repository is made of above its
//! files, where records are kept, and how a
//! JSON-RPC line is read and answered.

pub mod aliases;
pub mod anchoring;
pub mod attention;
pub mod cache;
pub mod freshness;
pub mod graph;
pub mod history;
pub mod indexing;
pub mod languages;
pub mod lines;
pub mod precise;
pub mod proofs;
pub mod reading;
pub mod store;
pub mod structure;
pub mod worked;
