// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The vocabulary Logos speaks.
//!
//! Every other crate of the workspace states what it knows about a codebase
//! in these terms, and this crate names none of them, so that a parser's, a
//! store's or a protocol's own types cannot become what a fact is.

pub mod provenance;

pub use provenance::Provenance;
