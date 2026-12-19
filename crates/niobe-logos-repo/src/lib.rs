// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Reading a repository safely.
//!
//! A repository is hostile input: a file can be a FIFO that never answers,
//! a link to `/dev/zero` or out of the repository, or a directory swapped
//! for a link between two reads. [`Root`] is the one way Logos reads a
//! file of one — a regular file only, to a stated size, opened by the
//! directories on the way from the root with no link followed — and every
//! refusal is a [`ReadError`] that says what was found, never a panic or a
//! hang.

mod read;

pub use read::{ReadError, Refusal, Root};
