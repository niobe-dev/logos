// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Where a record in the repository came from: never committed, or added by
//! a commit whose author is the operator, someone else, or not known. A
//! record committed by someone else arrived with the clone, and is shown as
//! theirs whatever author it names inside.

use std::collections::BTreeMap;
use std::path::Path;

use niobe_logos_core::RepoPath;
use niobe_logos_core::ids::CommitId;
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_proto::answer;
use niobe_logos_repo::{Brought, Git, Limits};

use crate::{Failure, failed};

/// The most of an author's email shown.
const AUTHOR_SHOWN: usize = 200;

/// What is said of a record in a folder in no repository.
const UNSAID: &str = "no git repository here says who added it";

/// Whose commit added a record, by the email it was authored under against
/// the one git would author the operator's next commit with. Anyone can
/// write any email into a commit, so this tells a record that arrived with
/// the clone from one the operator committed, not who wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Whose {
    /// Authored under the operator's email.
    You,
    /// Authored under another email.
    SomeoneElse,
    /// Git works out no email for the operator, so it cannot be compared.
    NotKnown,
}

/// Where one record came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Kept in the data directory, on this machine alone.
    Private,
    /// In the repository's records directory, and no commit on the way to
    /// the one checked out added it.
    Uncommitted,
    /// In the records directory of a folder in no git repository, so
    /// nothing says whether it was made here or came with the folder.
    Unsaid,
    /// Added by a commit on the way to the one checked out.
    Committed {
        commit: CommitId,
        author: String,
        whose: Whose,
    },
}

impl Origin {
    /// Whether the record may be someone else's: committed under an email
    /// that is not the operator's, or one that cannot be compared, or in a
    /// folder with no repository to say. Such a
    /// record speaks for nobody here, and hides none of the operator's.
    pub(crate) const fn foreign(&self) -> bool {
        match self {
            Self::Committed { whose, .. } => match whose {
                Whose::You => false,
                Whose::SomeoneElse | Whose::NotKnown => true,
            },
            Self::Unsaid => true,
            Self::Private | Self::Uncommitted => false,
        }
    }

    /// The commit that added the record, where one did.
    pub(crate) const fn commit(&self) -> Option<&CommitId> {
        match self {
            Self::Committed { commit, .. } => Some(commit),
            Self::Private | Self::Uncommitted | Self::Unsaid => None,
        }
    }

    /// Where the record came from, in words an answer carries to an agent:
    /// no author's email, which whoever made the commit wrote, so that none
    /// of it reaches the agent outside what an answer quotes.
    pub(crate) fn said(&self) -> String {
        match self {
            Self::Private => "kept on this machine alone, never committed".to_owned(),
            Self::Uncommitted => "not committed yet".to_owned(),
            Self::Unsaid => UNSAID.to_owned(),
            Self::Committed { whose, .. } => match whose {
                Whose::You => "added in that commit, by you".to_owned(),
                Whose::SomeoneElse => "added in that commit by someone else, so it came with \
                                       the repository and is not yours"
                    .to_owned(),
                Whose::NotKnown => "added in that commit; git names no email for you, so \
                                    whether that was you is not known"
                    .to_owned(),
            },
        }
    }

    /// Who added the record, in a few words for a line of a listing.
    pub(crate) fn short(&self) -> String {
        match self {
            Self::Private => "private: kept on this machine alone".to_owned(),
            Self::Uncommitted => "not committed yet".to_owned(),
            Self::Unsaid => UNSAID.to_owned(),
            Self::Committed {
                commit,
                author,
                whose,
            } => {
                let commit = commit.as_str().get(..12).unwrap_or_else(|| commit.as_str());
                match whose {
                    Whose::You => format!("added by you in {commit}"),
                    Whose::SomeoneElse => format!(
                        "added by someone else, {}, in {commit}: it came with the repository",
                        shown(author)
                    ),
                    Whose::NotKnown => format!(
                        "added by {} in {commit}; whether that is you is not known",
                        shown(author)
                    ),
                }
            }
        }
    }

    /// Whose the record is, as an answer carries it.
    pub(crate) const fn whose(&self) -> answer::Whose {
        match self {
            Self::Private => answer::Whose::ThisMachine,
            Self::Uncommitted => answer::Whose::NotCommitted,
            Self::Unsaid => answer::Whose::NotKnown,
            Self::Committed { whose, .. } => match whose {
                Whose::You => answer::Whose::Yours,
                Whose::SomeoneElse => answer::Whose::SomeoneElse,
                Whose::NotKnown => answer::Whose::NotKnown,
            },
        }
    }

    /// Where the record came from, as an answer carries it.
    pub(crate) fn introduced(&self) -> answer::Introduced {
        answer::Introduced {
            commit: self.commit().map(|commit| commit.as_str().to_owned()),
            said: self.said(),
            whose: self.whose(),
        }
    }
}

/// The commit that added each file under a directory of the repository,
/// and the operator's email to tell whose each is.
#[derive(Debug, Default)]
pub(crate) struct Origins {
    added: BTreeMap<RepoPath, Brought>,
    you: Option<String>,
    /// There is no repository, so nothing says where any file came from.
    unsaid: bool,
}

impl Origins {
    /// What git says of the files under `dir` of the repository at `root`;
    /// nothing asked where nothing is checked out, or where there is no
    /// repository.
    pub(crate) fn read(git: Option<&Git>, root: &Path, dir: &RepoPath) -> Result<Self, Failure> {
        let Some(git) = git else {
            return Ok(Self {
                unsaid: true,
                ..Self::default()
            });
        };
        if git.head(root, Limits::default()).map_err(failed)?.is_none() {
            return Ok(Self::default());
        }
        Ok(Self {
            added: git.added(root, dir, Limits::default()).map_err(failed)?,
            you: git.author(root, Limits::default()).map_err(failed)?,
            unsaid: false,
        })
    }

    /// Where the file at `path` in the repository came from.
    pub(crate) fn of(&self, path: &RepoPath) -> Origin {
        let Some(brought) = self.added.get(path) else {
            return match self.unsaid {
                true => Origin::Unsaid,
                false => Origin::Uncommitted,
            };
        };
        let whose = match &self.you {
            None => Whose::NotKnown,
            Some(you) if you.eq_ignore_ascii_case(&brought.author) => Whose::You,
            Some(_) => Whose::SomeoneElse,
        };
        Origin::Committed {
            commit: brought.commit.clone(),
            author: brought.author.clone(),
            whose,
        }
    }
}

/// An author's email as a line shows it.
fn shown(author: &str) -> String {
    match author.is_empty() {
        true => "no email".to_owned(),
        false => defuse(author, Shape::Line, AUTHOR_SHOWN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit() -> CommitId {
        CommitId::new(&"a".repeat(40)).expect("forty hex digits name a commit")
    }

    #[test]
    fn a_record_committed_under_another_email_is_foreign_and_says_whose() {
        let commit = commit();
        let origin = Origin::Committed {
            commit: commit.clone(),
            author: "other@example.com".to_owned(),
            whose: Whose::SomeoneElse,
        };
        assert!(origin.foreign());
        assert!(origin.short().contains("someone else, other@example.com"));
        assert_eq!(origin.whose(), answer::Whose::SomeoneElse);
    }

    #[test]
    fn a_record_whose_author_cannot_be_compared_is_foreign_too() {
        let commit = commit();
        let origin = Origin::Committed {
            commit: commit.clone(),
            author: "a@example.com".to_owned(),
            whose: Whose::NotKnown,
        };
        assert!(origin.foreign());
        assert!(origin.said().contains("not known"));
    }

    #[test]
    fn the_operators_own_records_are_not_foreign() {
        let commit = commit();
        for origin in [
            Origin::Private,
            Origin::Uncommitted,
            Origin::Committed {
                commit: commit.clone(),
                author: "me@example.com".to_owned(),
                whose: Whose::You,
            },
        ] {
            assert!(!origin.foreign(), "{origin:?}");
        }
    }

    #[test]
    fn an_email_that_would_act_on_a_terminal_is_defused() {
        let commit = commit();
        let origin = Origin::Committed {
            commit: commit.clone(),
            author: "x\u{1b}]52;c;aGk=\u{7}@example.com".to_owned(),
            whose: Whose::SomeoneElse,
        };
        assert!(!origin.short().contains('\u{1b}'));
        assert!(!origin.said().contains('\u{7}'));
        assert!(!origin.said().contains("example.com"), "{}", origin.said());
    }
}
