// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Records: what Logos keeps that no analysis of the code can derive again,
//! one file each, in the format `docs/records.md` lays out.
//!
//! A record is written in one form, so the same decision is the same bytes
//! on every machine, and named by the SHA-256 of those bytes, so it is never
//! changed in place and two branches that wrote records merge with no
//! conflict. A record is read as bytes from anywhere: bounded before it is
//! parsed, checked key by key, and refused where it holds a key this version
//! does not know. This crate reads and writes bytes and touches no file.

mod civil;
mod extensions;
mod read;
mod write;

use niobe_logos_core::{Decision, Sha256, Timestamp};

pub use extensions::{EXTENSION_TEXT, Extensions};
pub use read::{Read, ReadError, read, read_named};
pub use write::{WriteError, Written, write, write_withdrawal};

/// The format's version this crate writes and reads.
pub const VERSION: u64 = 1;

/// The most bytes a record file holds.
pub const FILE: usize = 32 * 1024;

/// A decision and what others keep beside it under their own namespaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    decision: Decision,
    extensions: Extensions,
}

impl Recorded {
    /// `decision`, with `extensions` beside it.
    #[must_use]
    pub const fn new(decision: Decision, extensions: Extensions) -> Self {
        Self {
            decision,
            extensions,
        }
    }

    /// The decision.
    #[must_use]
    pub const fn decision(&self) -> &Decision {
        &self.decision
    }

    /// What others keep beside it.
    #[must_use]
    pub const fn extensions(&self) -> &Extensions {
        &self.extensions
    }
}

/// The name a record whose bytes hash to `hash` is kept under: the hash in
/// lowercase hex, then `.md`.
#[must_use]
pub fn name_of(hash: &Sha256) -> String {
    let written = hash.to_string();
    let hex = written.strip_prefix(Sha256::PREFIX).unwrap_or(&written);
    format!("{hex}.md")
}

/// `at` as a record writes it, `2026-12-19T14:02:00.123Z`; `None` outside
/// the years 0 to 9999, which no record holds.
#[must_use]
pub fn written_time(at: Timestamp) -> Option<String> {
    civil::Civil::of(at).map(|at| {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            at.year, at.month, at.day, at.hour, at.minute, at.second, at.milli
        )
    })
}
