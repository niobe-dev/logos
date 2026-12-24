// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos init` registering `logos mcp` with the agents' harnesses: for
//! the repository, in the files Claude Code and Codex read from it; for
//! the user, through each CLI's own `mcp add`, since a user's settings are
//! the CLI's to write and never Logos's.
//!
//! Codex shows the model no server's instructions, so for the repository
//! the same words go into `AGENTS.md`, which it does show.

use std::ffi::OsStr;
use std::path::Path;

use niobe_logos_core::RepoPath;
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_repo::{Access, Added, Limits, Program, ReadError, Refusal, Replaced, Root};
use serde_json::{Map, Value, json};
use toml::de::{DeTable, DeValue};

use crate::serving::instructions;
use crate::{Failure, PATH_SHOWN, failed};

/// The name the server is registered under, and the program started.
const NAME: &str = "logos";

/// The most of a settings file read to add the server to it.
const SETTINGS_MOST: u64 = 1 << 20;

/// The heading the decision request opens with in `AGENTS.md`, by which a
/// file already holding it is known.
const HEADING: &str = "## Decisions recorded with Logos";

/// Where the server is registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// In the repository's own files, committed with it.
    Project,
    /// In the user's settings, through each CLI.
    User,
}

/// Registers `logos mcp` at `scope`, a line for each harness saying what
/// was done.
pub(crate) fn register(root: &Path, scope: Scope) -> Result<String, Failure> {
    let mut out = String::from("the MCP server `logos mcp`:\n");
    match scope {
        Scope::Project => {
            let opened = Root::open(root).map_err(failed)?;
            out.push_str(&format!("  .mcp.json {}\n", mcp_json(&opened)?));
            out.push_str(&format!("  .codex/config.toml {}\n", codex_toml(&opened)?));
            out.push_str(&format!("  AGENTS.md {}\n", agents_md(&opened)?));
        }
        Scope::User => {
            for (cli, args) in [
                (
                    "claude",
                    &["mcp", "add", "-s", "user", NAME, "--", NAME, "mcp"][..],
                ),
                ("codex", &["mcp", "add", NAME, "--", NAME, "mcp"][..]),
            ] {
                out.push_str(&format!("  {cli}: {}\n", added_by(cli, args)));
            }
            out.push_str(
                "  codex shows the model no server's instructions: `logos init` without --user writes them into the repository's AGENTS.md\n",
            );
        }
    }
    if Program::find(NAME, std::env::var_os("PATH").as_deref()).is_none() {
        out.push_str(
            "  logos is not on the absolute entries of PATH, and each harness starts `logos mcp` by its name: put it there\n",
        );
    }
    Ok(out)
}

/// The server as `.mcp.json` names it.
fn server() -> Value {
    json!({ "command": NAME, "args": ["mcp"] })
}

/// `logos` added to the servers of `.mcp.json`, or the file made.
fn mcp_json(root: &Root) -> Result<String, Failure> {
    let path = repo_path(".mcp.json")?;
    let Some(was) = settings(root, &path)? else {
        let mut made = serde_json::to_string_pretty(&json!({ "mcpServers": { NAME: server() } }))
            .map_err(failed)?;
        made.push('\n');
        return added(
            root,
            &path,
            &made,
            "made: it registers logos for Claude Code",
        );
    };
    let mut read: Value = serde_json::from_str(&was).map_err(|why| {
        failed(format!(
            ".mcp.json is not JSON, so logos was not added to it: {why}"
        ))
    })?;
    let Some(top) = read.as_object_mut() else {
        return Ok("is no JSON object, so logos was not added to it".to_owned());
    };
    let servers = top
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(servers) = servers.as_object_mut() else {
        return Ok(
            "holds an `mcpServers` that is no object, so logos was not added to it".to_owned(),
        );
    };
    match servers.get(NAME) {
        Some(found) if *found == server() => return Ok("already registers logos".to_owned()),
        Some(_) => {
            return Ok("names a server `logos` of its own, left as it is".to_owned());
        }
        None => {}
    }
    servers.insert(NAME.to_owned(), server());
    let mut written = serde_json::to_string_pretty(&read).map_err(failed)?;
    written.push('\n');
    replaced(
        root,
        &path,
        &was,
        &written,
        "now registers logos for Claude Code",
    )
}

/// The server as Codex's `config.toml` names it.
fn codex_table() -> String {
    format!("[mcp_servers.{NAME}]\ncommand = \"{NAME}\"\nargs = [\"mcp\"]\n")
}

/// `logos` added to the servers of `.codex/config.toml`, or the file made.
fn codex_toml(root: &Root) -> Result<String, Failure> {
    let path = repo_path(".codex/config.toml")?;
    let said = "registers logos for Codex, which reads it once it trusts the project";
    let Some(was) = settings(root, &path)? else {
        return added(root, &path, &codex_table(), &format!("made: it {said}"));
    };
    let parsed = DeTable::parse(&was).map_err(|why| {
        failed(format!(
            ".codex/config.toml is not TOML, so logos was not added to it: {}",
            why.message()
        ))
    })?;
    if let Some(found) = entry(parsed.get_ref(), "mcp_servers") {
        let DeValue::Table(servers) = found else {
            return Ok(
                "holds an `mcp_servers` that is no table, so logos was not added to it".to_owned(),
            );
        };
        if entry(servers, NAME).is_some() {
            return Ok("already names a server `logos`, left as it is".to_owned());
        }
    }
    let separator = match was.ends_with('\n') || was.is_empty() {
        true => "\n",
        false => "\n\n",
    };
    let written = format!("{was}{separator}{}", codex_table());
    if DeTable::parse(&written).is_err() {
        return Ok("declares `mcp_servers` so that a table may not be added under it, so logos was not added to it".to_owned());
    }
    replaced(root, &path, &was, &written, &format!("now {said}"))
}

/// The value under `key` in `table`.
fn entry<'a>(table: &'a DeTable<'_>, key: &str) -> Option<&'a DeValue<'a>> {
    table
        .iter()
        .find(|(name, _)| name.get_ref().as_ref() == key)
        .map(|(_, value)| value.get_ref())
}

/// The decision request, as `AGENTS.md` holds it.
fn agents_section() -> String {
    format!(
        "{HEADING}\n\nThe MCP server `logos` (`logos mcp`) has the tools `decide`, `node` and `graph`.\n\n{}\n",
        instructions(true)
    )
}

/// The decision request added to `AGENTS.md`, or the file made with it.
fn agents_md(root: &Root) -> Result<String, Failure> {
    let path = repo_path("AGENTS.md")?;
    let Some(was) = settings(root, &path)? else {
        return added(
            root,
            &path,
            &agents_section(),
            "made: it asks an agent such as Codex, which shows no server's instructions, to record its decisions",
        );
    };
    if was.lines().any(|line| line.trim_end() == HEADING) {
        return Ok("already asks for decisions to be recorded".to_owned());
    }
    let separator = match was.ends_with("\n\n") || was.is_empty() {
        true => "",
        false if was.ends_with('\n') => "\n",
        false => "\n\n",
    };
    let written = format!("{was}{separator}{}", agents_section());
    replaced(
        root,
        &path,
        &was,
        &written,
        "now asks an agent such as Codex, which shows no server's instructions, to record its decisions",
    )
}

fn repo_path(text: &str) -> Result<RepoPath, Failure> {
    RepoPath::new(text).map_err(failed)
}

/// The text of the settings file at `path`; none where nothing is there.
fn settings(root: &Root, path: &RepoPath) -> Result<Option<String>, Failure> {
    match root.read_text(path, SETTINGS_MOST) {
        Ok(text) => Ok(Some(text)),
        Err(error) if missing(&error) => Ok(None),
        Err(error) => Err(failed(error)),
    }
}

const fn missing(error: &ReadError) -> bool {
    matches!(error.why(), Refusal::Missing)
}

/// A new file at `path` holding `text`; `said` where it was made.
fn added(root: &Root, path: &RepoPath, text: &str, said: &str) -> Result<String, Failure> {
    match root
        .add(path, text.as_bytes(), Access::Shared)
        .map_err(failed)?
    {
        Added::Written => Ok(said.to_owned()),
        Added::AlreadyThere => {
            Ok("appeared while it was being made, and was left as it is".to_owned())
        }
    }
}

/// The file at `path` replaced with `text` where it still holds `was`;
/// `said` where it was.
fn replaced(
    root: &Root,
    path: &RepoPath,
    was: &str,
    text: &str,
    said: &str,
) -> Result<String, Failure> {
    match root
        .replace(path, was.as_bytes(), text.as_bytes(), Access::Shared)
        .map_err(failed)?
    {
        Replaced::Written => Ok(said.to_owned()),
        Replaced::Changed => Ok("changed while it was read, and was left as it is".to_owned()),
    }
}

/// `cli mcp add …` run, in words: what it said, or why it did not run.
fn added_by(cli: &str, args: &[&str]) -> String {
    let Some(program) = Program::find(cli, std::env::var_os("PATH").as_deref()) else {
        return format!(
            "not on the absolute entries of PATH, so nothing was registered with {cli}"
        );
    };
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    // From the temporary directory, so the CLI reads no repository's own
    // settings while it writes the user's.
    match program.run(&std::env::temp_dir(), &args, &[], Limits::default()) {
        Ok(ran) if ran.status.success() => "registered logos at user scope".to_owned(),
        Ok(ran) => format!(
            "did not register logos: {}",
            defuse(&ran.first_said(), Shape::Line, PATH_SHOWN)
        ),
        Err(error) => format!(
            "did not run: {}",
            defuse(&error.to_string(), Shape::Line, PATH_SHOWN)
        ),
    }
}
