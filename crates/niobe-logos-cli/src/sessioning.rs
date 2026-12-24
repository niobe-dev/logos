// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The session each commit was made in, as the program driving the agent
//! says when a commit appears in one (`logos serve`'s `committed`), and read
//! back with the commits `logos history` lists.
//!
//! A link is a `Recorded` fact: it says what happened, and what happened does
//! not change, so the first session a commit is told with stands, and the
//! commit told again, of that session or another, is left as it is. Links
//! are kept on this machine alone, under the data directory beside the
//! repository's private records, since a session's id names something only
//! this machine's harness knows. A commit is not looked for in the
//! repository: it is taken as the program names it, which read it from git.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use niobe_logos_cli::store;
use niobe_logos_core::{CommitId, SessionId};
use niobe_logos_proto::answer::Linked;
use niobe_logos_proto::ask::Committed;
use niobe_logos_repo::{Access, Added, Root};

use crate::{Failure, failed};

/// The most of a link's file read: a session's id and a line's end.
const LINK_BYTES: u64 = niobe_logos_core::ids::LONGEST as u64 + 1;

/// Links `asked`'s commit to its session, in the repository the process is
/// run in, unless it is linked already.
pub(crate) fn link(asked: &Committed) -> Result<Linked, Failure> {
    let commit = CommitId::new(&asked.commit)
        .map_err(|why| failed(format!("`commit` is no commit's full name: {why}")))?;
    let session = SessionId::new(&asked.session)
        .map_err(|why| failed(format!("`session` is no session's id: {why}")))?;
    let root = crate::place()?.root;
    link_in(
        &root,
        &store::data_of_this_process().map_err(failed)?,
        &commit,
        &session,
    )
}

/// [`link`] in the repository at `root`, its links kept under `data`.
fn link_in(
    root: &Path,
    data: &Path,
    commit: &CommitId,
    session: &SessionId,
) -> Result<Linked, Failure> {
    if data.starts_with(root) {
        return Err(failed(format!(
            "the data directory {} is inside the repository, and a commit's session is kept outside it",
            crate::shown(data)
        )));
    }
    std::fs::create_dir_all(data).map_err(failed)?;
    let kept = Root::open(data).map_err(failed)?;
    let path = store::sessions(root)
        .child(commit.as_str())
        .map_err(failed)?;
    let added = kept
        .add(&path, format!("{session}\n").as_bytes(), Access::Owner)
        .map_err(failed)?;
    let linked = match added {
        Added::Written => session.to_string(),
        Added::AlreadyThere => read_link(&kept, &path).ok_or_else(|| {
            failed("the commit's session was kept before, and what is kept there is no session")
        })?,
    };
    Ok(Linked {
        commit: commit.to_string(),
        session: linked,
        already_there: matches!(added, Added::AlreadyThere),
    })
}

/// The session the file at `path` under `kept` names, where it names one.
fn read_link(kept: &Root, path: &niobe_logos_core::RepoPath) -> Option<String> {
    let text = kept.read_text(path, LINK_BYTES.saturating_add(1)).ok()?;
    let session = text.strip_suffix('\n').unwrap_or(&text);
    SessionId::new(session)
        .ok()
        .map(|session| session.to_string())
}

/// The session each of `commits` was made in, of the repository at `root`,
/// where one was told: a commit linked to none, or whose link cannot be
/// read, is left out, since a link is a note beside a commit and never what
/// a listing of commits turns on.
pub(crate) fn sessions_of<'a>(
    root: &Path,
    commits: impl IntoIterator<Item = &'a str>,
) -> BTreeMap<String, String> {
    let Ok(data) = store::data_of_this_process() else {
        return BTreeMap::new();
    };
    sessions_in(root, &data, commits)
}

fn sessions_in<'a>(
    root: &Path,
    data: &Path,
    commits: impl IntoIterator<Item = &'a str>,
) -> BTreeMap<String, String> {
    let Ok(kept) = Root::open(data) else {
        return BTreeMap::new();
    };
    let dir = store::sessions(root);
    let Ok(listed) = kept.list(&dir, store::MOST) else {
        return BTreeMap::new();
    };
    let wanted: BTreeSet<&str> = commits.into_iter().collect();
    listed
        .names()
        .iter()
        .filter(|name| wanted.contains(name.as_str()))
        .filter_map(|name| {
            let session = read_link(&kept, &dir.child(name).ok()?)?;
            Some((name.clone(), session))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory with a repository root and a data directory in it,
    /// removed when dropped.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let at = std::env::temp_dir()
                .join(format!("logos-sessioning-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(at.join("repo")).expect("the scratch directory is made");
            Self(at)
        }

        fn root(&self) -> std::path::PathBuf {
            self.0.join("repo")
        }

        fn data(&self) -> std::path::PathBuf {
            self.0.join("data")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn commit(digit: char) -> CommitId {
        CommitId::new(&digit.to_string().repeat(40)).expect("40 hex digits")
    }

    fn session(id: &str) -> SessionId {
        SessionId::new(id).expect("a session's id")
    }

    #[test]
    fn a_commit_is_linked_to_the_first_session_told_and_read_back_with_it() {
        let scratch = Scratch::new("first");
        let (root, data) = (scratch.root(), scratch.data());
        let first =
            link_in(&root, &data, &commit('a'), &session("niobe:7")).expect("the link is kept");
        assert_eq!(
            first,
            Linked {
                commit: "a".repeat(40),
                session: "niobe:7".to_owned(),
                already_there: false,
            }
        );
        let again = link_in(&root, &data, &commit('a'), &session("niobe:8"))
            .expect("the link is read back");
        assert_eq!(again.session, "niobe:7", "the first session stands");
        assert!(again.already_there);
        link_in(&root, &data, &commit('b'), &session("niobe:8")).expect("the link is kept");

        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let c = "c".repeat(40);
        assert_eq!(
            sessions_in(&root, &data, [a.as_str(), c.as_str()]),
            BTreeMap::from([(a.clone(), "niobe:7".to_owned())]),
            "only the commits asked about, and only those linked"
        );
        assert_eq!(sessions_in(&root, &data, [b.as_str()])[&b], "niobe:8");
    }

    #[test]
    fn another_repositorys_links_and_a_link_that_is_no_session_are_not_read() {
        let scratch = Scratch::new("apart");
        let (root, data) = (scratch.root(), scratch.data());
        link_in(&root, &data, &commit('a'), &session("niobe:7")).expect("the link is kept");
        let other = scratch.0.join("other");
        let a = "a".repeat(40);
        assert!(sessions_in(&other, &data, [a.as_str()]).is_empty());

        let path = data
            .join(store::sessions(&root).as_str())
            .join("b".repeat(40));
        std::fs::write(&path, "has a space\n").expect("the file is written");
        let b = "b".repeat(40);
        assert!(sessions_in(&root, &data, [b.as_str()]).is_empty());
        assert!(
            link_in(&root, &data, &commit('b'), &session("niobe:9")).is_err(),
            "a link that is no session is said, not taken for one"
        );
    }

    #[test]
    fn a_data_directory_inside_the_repository_keeps_no_link() {
        let scratch = Scratch::new("inside");
        let root = scratch.root();
        assert!(link_in(&root, &root.join("data"), &commit('a'), &session("s")).is_err());
        assert!(!root.join("data").exists());
    }

    #[test]
    fn with_no_data_directory_there_are_no_links_and_nothing_fails() {
        let scratch = Scratch::new("none");
        let a = "a".repeat(40);
        assert!(sessions_in(&scratch.root(), &scratch.data(), [a.as_str()]).is_empty());
    }
}
