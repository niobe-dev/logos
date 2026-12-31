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
//! hang. [`Root::add`] adds a file the same way, never over one already
//! there and never through a link, and [`Root::replace`] writes over one
//! only where it still holds what it was read as. [`Git`] is how the files to
//! read are found in a git repository: git's own list of them, tracked and
//! untracked but not ignored, from a `git` found on the absolute entries of
//! `PATH`, read to a bound and waited for to a deadline, every failure a
//! [`GitError`] naming what was run. [`files_under`] is how they are found in
//! a folder that is in none.

mod add;
mod folder;
mod git;
mod history;
mod ignore;
mod program;
mod read;

pub use add::{Access, Added, Listed, Removed, Replaced, Unwritable, WriteError};
pub use folder::{ENTRIES, FolderError, Walked, files_under};
pub use git::{Brought, Change, Git, GitError, Listing, Unlistable, Unlisted};
pub use history::{BlobId, Commit, FileChange, Hunk, Version};
pub use program::{DEADLINE, Limits, OUTPUT, Program, Ran, RunError};
pub use read::{Links, ReadError, Refusal, Root, open_regular};
