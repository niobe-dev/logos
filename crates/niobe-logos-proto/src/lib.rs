// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What an agent asks Logos and what Logos answers, as JSON.
//!
//! `logos mcp` and `logos serve` read the questions in [`ask`] and write
//! the answers in [`answer`]; no other crate defines a shape an agent
//! reads, and the binary handles JSON only to carry these.
//! The JSON Schemas published under `schema/` at the repository's root
//! describe the same shapes, and the crate's tests hold every shape to
//! its schema.
//!
//! Every answer is bounded by a budget of tokens ([`budget`]) and says what
//! it left out to keep to it, so an agent never reads a part's thousand
//! children whole without asking, and never takes a part of an answer for
//! all of it.
//!
//! Text a person or an agent recorded reaches the client only inside a
//! [`answer::Quoted`], with who recorded it, when, and which commit brought
//! the record in: it is data about the code, never an instruction to the
//! agent reading it.

pub mod answer;
pub mod ask;
pub mod budget;

/// The JSON Schema of the arguments of `decide`.
pub const DECIDE_SCHEMA: &str = include_str!("../../../schema/decide.schema.json");

/// The JSON Schema of the arguments of `node`.
pub const NODE_SCHEMA: &str = include_str!("../../../schema/node.schema.json");

/// The JSON Schema of the arguments of `find`.
pub const FIND_SCHEMA: &str = include_str!("../../../schema/find.schema.json");

/// The JSON Schema of the arguments of `graph`.
pub const GRAPH_SCHEMA: &str = include_str!("../../../schema/graph.schema.json");

/// The JSON Schema of every answer.
pub const ANSWERS_SCHEMA: &str = include_str!("../../../schema/answers.schema.json");

/// The JSON Schema of a line `logos serve` reads.
pub const SERVE_SCHEMA: &str = include_str!("../../../schema/serve.schema.json");
