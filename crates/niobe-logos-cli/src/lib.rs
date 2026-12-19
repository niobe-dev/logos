// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What the `logos` binary does, apart from reading its arguments: where
//! the index is kept, indexing a repository into it, where a decision lands,
//! how the parts it holds stand now, and where records are kept.

pub mod anchoring;
pub mod cache;
pub mod freshness;
pub mod graph;
pub mod indexing;
pub mod precise;
pub mod store;
