// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Where records are kept and how they are read back: shared ones under the
//! repository's `.logos/records/`, committed with the code, and private ones
//! under the user's data directory, readable by the user alone.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use niobe_logos_core::{Label, RepoPath, Sha256};
use niobe_logos_records::{FILE, Read, Recorded, read_named};
use niobe_logos_repo::{Refusal, Root, Unwritable};

/// The directory of the repository shared records are kept in.
pub const SHARED: &str = ".logos/records";

/// The most records a directory is read to.
pub const MOST: usize = 100_000;

/// The directory under the user's data directory Logos keeps its own in.
const NAME: &str = "logos";

/// What `logos init` writes beside the shared records.
pub const README: &str = "\
Each file here is a record Logos keeps: a decision about the code, what was
decided, why, and the part of the code it is about. A record is named by the
SHA-256 of its bytes and is never changed: a correction is a new record that
supersedes the old one, so two branches that add records merge with no
conflict. Everything here is committed with the code; `logos decide --private`
keeps a record on this machine instead.
";

/// What `logos init` writes so that git never converts a record's line
/// endings, which would leave it under a name that is not its hash.
pub const ATTRIBUTES: &str = "*.md -text\n";

/// The user's data directory Logos keeps its own in, read from the
/// environment `var` gives: `LOGOS_DATA_DIR` where it is set, else `logos`
/// under `XDG_DATA_HOME`, else under `~/Library/Application Support` on
/// macOS and `~/.local/share` elsewhere. A relative value is passed over,
/// as it is for the cache.
pub fn data_directory(
    var: impl Fn(&str) -> Option<OsString>,
    macos: bool,
) -> Result<PathBuf, StoreError> {
    let absolute = |name: &str| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if let Some(chosen) = absolute("LOGOS_DATA_DIR") {
        return Ok(chosen);
    }
    if let Some(data) = absolute("XDG_DATA_HOME") {
        return Ok(data.join(NAME));
    }
    let home = absolute("HOME").ok_or(StoreError::NoHome)?;
    Ok(match macos {
        true => home.join("Library/Application Support").join(NAME),
        false => home.join(".local/share").join(NAME),
    })
}

/// The data directory of this process's environment.
pub fn data_of_this_process() -> Result<PathBuf, StoreError> {
    data_directory(|name| std::env::var_os(name), cfg!(target_os = "macos"))
}

/// The directory, under the data directory, the private records of the
/// repository at `root` are kept in: named by the SHA-256 of the root's
/// path, so that no repository's name is written where another could read
/// it.
pub fn private(root: &Path) -> RepoPath {
    kept_for(root, "records")
}

/// The directory, under the data directory, the session each commit of the
/// repository at `root` was made in is kept in, beside its private records:
/// a file a commit, named by its full name, holding the session's id.
pub fn sessions(root: &Path) -> RepoPath {
    kept_for(root, "sessions")
}

/// The directory `what` of the repository at `root` is kept in under the
/// data directory, named by the SHA-256 of the root's path.
fn kept_for(root: &Path, what: &str) -> RepoPath {
    let hash = Sha256::of(root.as_os_str().as_encoded_bytes()).to_string();
    let hex = hash.strip_prefix(Sha256::PREFIX).unwrap_or(&hash);
    RepoPath::new(&format!("private/{hex}/{what}")).unwrap_or_else(|_| RepoPath::root())
}

/// Whether `name` is a record's: 64 lowercase hex digits, then `.md`.
#[must_use]
pub fn is_record_name(name: &str) -> bool {
    name.strip_suffix(".md").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The records a directory holds, read back.
#[derive(Debug, Clone, Default)]
pub struct Records {
    /// Each decision, by its file's name.
    pub decisions: Vec<(String, Recorded)>,
    /// Each record of a kind this version does not know, by name.
    pub other_kinds: Vec<(String, Label)>,
    /// Each record of a newer version, by name.
    pub newer: Vec<(String, u64)>,
    /// Each file named as a record that could not be read, with why.
    pub unreadable: Vec<(String, String)>,
}

impl Records {
    /// The hashes the decisions name as superseded.
    #[must_use]
    pub fn superseded(&self) -> BTreeSet<Sha256> {
        self.decisions
            .iter()
            .filter_map(|(_, recorded)| recorded.decision().supersedes().copied())
            .collect()
    }

    /// Adds `other`'s records to these.
    pub fn extend(&mut self, other: Self) {
        self.decisions.extend(other.decisions);
        self.other_kinds.extend(other.other_kinds);
        self.newer.extend(other.newer);
        self.unreadable.extend(other.unreadable);
    }
}

/// The records of the directory `dir` under `root`, none where it is not
/// there; a file not named as a record is passed over.
pub fn read_all(root: &Root, dir: &RepoPath) -> Result<Records, StoreError> {
    let listed = match root.list(dir, MOST) {
        Ok(listed) => listed,
        Err(error) if matches!(error.why(), Unwritable::Missing { .. }) => {
            return Ok(Records::default());
        }
        Err(error) => return Err(StoreError::List(error.to_string())),
    };
    let mut records = Records::default();
    for name in listed.names().iter().filter(|name| is_record_name(name)) {
        let path = dir
            .child(name)
            .map_err(|error| StoreError::List(error.to_string()))?;
        let most = u64::try_from(FILE).unwrap_or(u64::MAX);
        let bytes = match root.read(&path, most) {
            Ok(bytes) => bytes,
            Err(error) => {
                let why = match error.why() {
                    Refusal::TooLarge { size, .. } => {
                        format!("{size} bytes, past the {FILE} a record holds")
                    }
                    other => other.to_string(),
                };
                records.unreadable.push((name.clone(), why));
                continue;
            }
        };
        match read_named(name, &bytes) {
            Ok(Read::Decision(recorded)) => records.decisions.push((name.clone(), *recorded)),
            Ok(Read::OtherKind { kind }) => records.other_kinds.push((name.clone(), kind)),
            Ok(Read::Newer { version }) => records.newer.push((name.clone(), version)),
            Err(error) => records.unreadable.push((name.clone(), error.to_string())),
        }
    }
    Ok(records)
}

/// A record named by a `logos decide --supersedes`: its hash as a record
/// names it (`sha256:` and the hex), its file's name, or the hex alone.
pub fn superseded_named(written: &str) -> Option<Sha256> {
    let hex = written
        .strip_prefix(Sha256::PREFIX)
        .or_else(|| written.strip_suffix(".md"))
        .unwrap_or(written);
    Sha256::parse(&format!("{}{hex}", Sha256::PREFIX)).ok()
}

/// The hosts that serve public repositories, where a remote's URL on one
/// means the records committed may be public.
const PUBLIC_HOSTS: [&str; 4] = ["github.com", "gitlab.com", "codeberg.org", "bitbucket.org"];

/// Whether `url`, a remote's as git holds it, is on a host that serves
/// public repositories: `https://host/…`, `ssh://user@host:port/…` and
/// `user@host:path` alike.
#[must_use]
pub fn on_public_host(url: &str) -> bool {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest,
        None => url,
    };
    let authority = rest.split(['/']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host_port.split(':').next().unwrap_or("");
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    PUBLIC_HOSTS
        .iter()
        .any(|public| host == *public || host == format!("www.{public}"))
}

/// Why a store of records could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// Neither `LOGOS_DATA_DIR`, `XDG_DATA_HOME` nor `HOME` names an
    /// absolute directory.
    NoHome,
    /// The directory could not be listed.
    List(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHome => f.write_str(
                "no data directory: set LOGOS_DATA_DIR, XDG_DATA_HOME or HOME to an absolute path",
            ),
            Self::List(why) => write!(f, "the records could not be listed: {why}"),
        }
    }
}

impl std::error::Error for StoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_on_a_public_host_is_found_however_its_url_is_written() {
        for url in [
            "https://github.com/someone/thing.git",
            "git@github.com:someone/thing.git",
            "ssh://git@gitlab.com:2222/someone/thing",
            "https://user:secret@Codeberg.org/someone/thing",
            "https://www.bitbucket.org/someone/thing",
        ] {
            assert!(on_public_host(url), "{url}");
        }
        for url in [
            "https://git.example.com/thing",
            "/srv/git/thing.git",
            "../thing",
            "https://github.com.example.net/thing",
            "https://example.net/github.com/thing",
        ] {
            assert!(!on_public_host(url), "{url}");
        }
    }

    #[test]
    fn only_a_hash_and_md_is_a_records_name() {
        assert!(is_record_name(&format!("{}.md", "a".repeat(64))));
        assert!(!is_record_name(&format!("{}.md", "A".repeat(64))));
        assert!(!is_record_name(&format!("{}.md", "a".repeat(63))));
        assert!(!is_record_name("README.md"));
        assert!(!is_record_name(&"a".repeat(64)));
    }

    #[test]
    fn a_record_superseded_is_named_by_its_hash_its_name_or_its_hex() {
        let hex = "ab".repeat(32);
        let hash = Sha256::parse(&format!("sha256:{hex}")).ok();
        assert!(hash.is_some());
        assert_eq!(superseded_named(&format!("sha256:{hex}")), hash);
        assert_eq!(superseded_named(&format!("{hex}.md")), hash);
        assert_eq!(superseded_named(&hex), hash);
        assert_eq!(superseded_named("abc"), None);
    }

    #[test]
    fn the_data_directory_follows_the_environment_and_only_absolute_values() {
        let chosen = |vars: &[(&str, &str)], macos: bool| {
            data_directory(
                |name| {
                    vars.iter()
                        .find(|(key, _)| *key == name)
                        .map(|(_, value)| OsString::from(value))
                },
                macos,
            )
        };
        assert_eq!(
            chosen(&[("LOGOS_DATA_DIR", "/d"), ("HOME", "/h")], true),
            Ok(PathBuf::from("/d"))
        );
        assert_eq!(
            chosen(&[("XDG_DATA_HOME", "/x"), ("HOME", "/h")], true),
            Ok(PathBuf::from("/x/logos"))
        );
        assert_eq!(
            chosen(&[("XDG_DATA_HOME", "x"), ("HOME", "/h")], true),
            Ok(PathBuf::from("/h/Library/Application Support/logos"))
        );
        assert_eq!(
            chosen(&[("HOME", "/h")], false),
            Ok(PathBuf::from("/h/.local/share/logos"))
        );
        assert_eq!(chosen(&[], false), Err(StoreError::NoHome));
    }
}
