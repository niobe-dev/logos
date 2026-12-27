// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What the program driving the agent says of its session, in the file
//! [`SESSION_FILE_VAR`] names: which session and model the agent deciding
//! is, and whether the session asks for decisions at all.
//!
//! An MCP client says neither who its agent is nor what it asks of it, so a
//! harness that knows — Niobe — keeps a file for `logos mcp` and names it in
//! the environment of the CLI that starts the server, which the server
//! inherits. Read again at each decision, since the session and the model
//! move while the server runs. A file that cannot be read says nothing, and
//! a part of it that is no id of a session or a model is left unknown rather
//! than refusing the decision it would have been recorded with.

use std::io::Read;
use std::path::Path;

use niobe_logos_core::{ModelId, SessionId};
use niobe_logos_proto::ask::By;
use niobe_logos_repo::{Links, open_regular};
use serde::Deserialize;

/// The variable that names the file.
pub(crate) const SESSION_FILE_VAR: &str = "LOGOS_SESSION_FILE";

/// The most of the file read: what it holds is a few hundred bytes.
const MOST_BYTES: u64 = 4 * 1024;

/// What the file says, each part as written there.
#[derive(Debug, Default, Deserialize)]
struct Said {
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    decisions: Option<bool>,
}

/// What the program driving the agent says of its session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Driven {
    /// The session, where it is one Logos can record.
    session: Option<String>,
    /// The model, where it is one Logos can record.
    model: Option<String>,
    /// Whether the session asks the agent for its decisions; where it does
    /// not, the server's instructions ask for none either.
    decisions: bool,
}

impl Driven {
    /// The author a decision the agent records is by: an agent, of the
    /// session and model the file names.
    pub(crate) fn by(&self) -> By {
        By::Agent {
            model: self.model.clone(),
            session: self.session.clone(),
        }
    }

    /// Whether the session asks the agent for its decisions.
    pub(crate) fn decisions(&self) -> bool {
        self.decisions
    }
}

/// What the file the environment names says, or `None` where it names none
/// or the file cannot be read as one.
pub(crate) fn driven() -> Option<Driven> {
    let path = std::env::var_os(SESSION_FILE_VAR)?;
    read(Path::new(&path))
}

/// The file at `path` read, only where what was opened is a regular file
/// ([`open_regular`]), so that a FIFO planted at the name is not waited
/// on, and only to [`MOST_BYTES`]. The program driving the session named
/// the path, so a link there is followed.
fn read(path: &Path) -> Option<Driven> {
    let mut text = Vec::new();
    open_regular(path, Links::Followed)
        .ok()?
        .take(MOST_BYTES.saturating_add(1))
        .read_to_end(&mut text)
        .ok()?;
    if text.len() as u64 > MOST_BYTES {
        return None;
    }
    parsed(&text)
}

/// `text` read as the file's JSON; a session that says nothing of decisions
/// asks for them, as one with no file does.
fn parsed(text: &[u8]) -> Option<Driven> {
    let said: Said = serde_json::from_slice(text).ok()?;
    Some(Driven {
        session: said
            .session
            .filter(|session| SessionId::new(session).is_ok()),
        model: said.model.filter(|model| ModelId::new(model).is_ok()),
        decisions: said.decisions.unwrap_or(true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_names_the_session_and_the_model_a_decision_is_by() {
        let driven = parsed(br#"{"session":"niobe:7","model":"claude-opus-5","decisions":false}"#);
        assert_eq!(
            driven,
            Some(Driven {
                session: Some("niobe:7".to_owned()),
                model: Some("claude-opus-5".to_owned()),
                decisions: false,
            })
        );
        assert_eq!(
            driven.map(|driven| driven.by()),
            Some(By::Agent {
                model: Some("claude-opus-5".to_owned()),
                session: Some("niobe:7".to_owned()),
            })
        );
    }

    #[test]
    fn a_part_not_known_yet_or_no_id_is_left_unknown_and_decisions_are_asked() {
        let driven = parsed(br#"{"session":null,"model":"has a space"}"#);
        assert_eq!(
            driven,
            Some(Driven {
                session: None,
                model: None,
                decisions: true,
            })
        );
    }

    #[test]
    fn a_file_that_is_not_the_files_json_says_nothing() {
        assert_eq!(parsed(b"not json"), None);
        assert_eq!(parsed(br#"{"decisions":"no"}"#), None);
    }

    #[test]
    fn a_directory_a_fifo_and_a_file_past_the_bound_say_nothing() {
        let dir = std::env::temp_dir().join(format!("logos-driving-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the temporary directory is writable");
        assert_eq!(read(&dir), None, "a directory is no file");
        let large = dir.join("large.json");
        let padded = format!(
            r#"{{"session":"s","model":"m","pad":"{}"}}"#,
            "x".repeat(MOST_BYTES as usize)
        );
        std::fs::write(&large, padded).expect("the file is written");
        assert_eq!(read(&large), None);
        let small = dir.join("small.json");
        std::fs::write(&small, r#"{"session":"s"}"#).expect("the file is written");
        assert!(read(&small).is_some());
        let pipe = dir.join("pipe.json");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.is_ok_and(|made| made.success()), "mkfifo makes a FIFO");
        assert_eq!(
            read(&pipe),
            None,
            "a FIFO is opened unwaited and says nothing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
