// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A small committed crate decisions are recorded on, `logos` run in it, and
//! the records it leaves.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Output};

use super::Scratch;

pub const HEADER: &str = "\
pub struct Header {
    size: usize,
}

impl Header {
    pub fn read(&self) -> usize {
        self.size + 1
    }
}
";

/// A committed crate of two files, nothing changed since.
pub fn repository() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("Cargo.toml", b"[package]\nname = \"notes\"\n");
    scratch.write("src/lib.rs", b"pub mod header;\npub mod body;\n");
    scratch.write("src/header.rs", HEADER.as_bytes());
    scratch.write("src/body.rs", b"pub fn body() {}\n");
    scratch.write("docs/notes.md", b"Not Rust.\n");
    scratch.commit_all();
    scratch
}

pub fn logos(scratch: &Scratch, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo().join("src"))
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .output()
        .expect("logos runs")
}

pub fn answer(scratch: &Scratch, args: &[&str]) -> String {
    let output = logos(scratch, args);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "logos {args:?} succeeds: {text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

/// Every record under `dir`, by name, with its bytes.
pub fn records_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| entry.expect("an entry"))
        .map(|entry| {
            (
                entry.file_name().into_string().expect("a UTF-8 name"),
                fs::read(entry.path()).expect("a record reads"),
            )
        })
        .filter(|(name, _)| name.len() == 67 && name.ends_with(".md"))
        .collect()
}

pub fn shared(scratch: &Scratch) -> BTreeMap<String, Vec<u8>> {
    records_in(&scratch.repo().join(".logos/records"))
}

/// Commits what is in the repository as `email` would, someone other than
/// the operator the scratch repository is configured for.
pub fn commit_as(scratch: &Scratch, email: &str) {
    scratch.git(&["add", "-A"]);
    scratch.git(&[
        "-c",
        "user.name=Other",
        "-c",
        &format!("user.email={email}"),
        "commit",
        "-qm",
        "theirs",
    ]);
}

/// Writes `text` into the shared records under its own name, as a record
/// is named by the digest of its bytes.
pub fn plant(scratch: &Scratch, text: &str) -> String {
    let digest = niobe_logos_core::Sha256::of(text.as_bytes()).to_string();
    let name = format!(
        "{}.md",
        digest
            .strip_prefix("sha256:")
            .expect("a digest names its kind")
    );
    fs::write(scratch.repo().join(".logos/records").join(&name), text).expect("planted");
    name
}

/// The `node` answer for `part` through `logos serve`, as an agent's client
/// asks it.
pub fn served_node(scratch: &Scratch, part: &str) -> serde_json::Value {
    served(
        scratch,
        "node",
        &serde_json::json!({ "part": part, "budget": 20_000 }),
    )
}

/// The answer to one `logos serve` request, its result or its error.
pub fn served_reply(
    scratch: &Scratch,
    method: &str,
    params: &serde_json::Value,
) -> serde_json::Value {
    reply_of(scratch, "serve", method, params)
}

/// The answer to one request `server`, `serve` or `mcp`, is asked, its
/// result or its error.
pub fn reply_of(
    scratch: &Scratch,
    server: &str,
    method: &str,
    params: &serde_json::Value,
) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_logos"))
        .arg(server)
        .current_dir(scratch.repo().join("src"))
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the server starts");
    let mut input = child.stdin.take().expect("its input is piped");
    let request = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": params,
    });
    writeln!(input, "{request}").expect("the request is written");
    drop(input);
    let mut line = String::new();
    BufReader::new(child.stdout.take().expect("its output is piped"))
        .read_line(&mut line)
        .expect("a reply is read");
    let _ = child.wait();
    serde_json::from_str(&line).unwrap_or_else(|_| panic!("a reply is JSON: {line:?}"))
}

/// The result of one `logos serve` request.
pub fn served(scratch: &Scratch, method: &str, params: &serde_json::Value) -> serde_json::Value {
    served_reply(scratch, method, params)["result"].clone()
}
