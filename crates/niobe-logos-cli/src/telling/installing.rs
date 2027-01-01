// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos hooks install --agent` and `logos hooks remove --agent`: the
//! hooks Claude Code runs `logos hook` by, written on the user's word into
//! the repository's `.claude/settings.local.json`, the settings the CLI
//! keeps for one user in one repository and keeps out of its commits. No
//! other command writes there, and a hook of anyone else's is left as it
//! is.
//!
//! The command ends `|| exit 0`, since an exit status of 2 is what holds a
//! call: a `logos` gone, or an older one that does not know the event and
//! refuses it as a usage error, then stops nothing.

use std::path::Path;

use niobe_logos_core::RepoPath;
use niobe_logos_repo::{Access, Added, ReadError, Refusal, Replaced, Root};
use serde_json::{Map, Value, json};

use super::{Event, prepared};
use crate::hooking::{Asked, logos_run, quoted};
use crate::{Failure, failed, place};

/// The settings the hooks are written in.
const SETTINGS: &str = ".claude/settings.local.json";

/// The most of it read.
const SETTINGS_MOST: u64 = 1 << 20;

/// The tools that open a file, whose calls are told of.
const TOOLS: &str = "Read|Edit|Write|NotebookEdit|Grep|Bash";

/// How a command written here ends, after the event, by which `remove`
/// knows it.
const ENDS: &str = " || exit 0";

/// `logos hooks <asked> --agent`, in the repository the working directory
/// is in.
pub(crate) fn run_agent_hooks(asked: Asked) -> Result<String, Failure> {
    let mut place = place()?;
    let root = Root::open(&place.root).map_err(failed)?;
    let path = RepoPath::new(SETTINGS).map_err(failed)?;
    let was = match root.read_text(&path, SETTINGS_MOST) {
        Ok(text) => Some(text),
        Err(error) if missing(&error) => None,
        Err(error) => return Err(failed(error)),
    };
    let mut settings = match was.as_deref() {
        None => Value::Object(Map::new()),
        Some(text) => serde_json::from_str(text).map_err(|why| {
            failed(format!(
                "{SETTINGS} is not JSON, so it was left as it is: {why}"
            ))
        })?,
    };
    match asked {
        Asked::Install => {
            let logos = logos_run(std::env::var_os("PATH").as_deref())?;
            take_out(&mut settings)?;
            put_in(&mut settings, &logos)?;
            let said = written(&root, &path, was.as_deref(), &settings)?;
            let prepared = prepared::prepare(&mut place)?;
            Ok(format!(
                "{SETTINGS} {said}\n  \
                 as Claude Code opens a file here, its agent is handed the decisions on it\n  \
                 no call is refused, and code with no decision on it adds nothing\n  \
                 keep that file out of commits; `logos hooks remove --agent` takes the hooks out\n\
                 decisions prepared: {prepared}\n"
            ))
        }
        Asked::Remove => {
            if !take_out(&mut settings)? {
                return Ok(format!("{SETTINGS} holds no hook of logos\n"));
            }
            let said = written(&root, &path, was.as_deref(), &settings)?;
            let _ = std::fs::remove_dir_all(prepared::directory(&place.cache, &place.root));
            Ok(format!("{SETTINGS} {said}: logos' hooks are taken out\n"))
        }
    }
}

const fn missing(error: &ReadError) -> bool {
    matches!(error.why(), Refusal::Missing)
}

fn command(logos: &str, event: Event) -> String {
    format!("{} hook {}{ENDS}", quoted(logos), event.name())
}

/// What Claude Code is asked to run on `event`: a call waits on what it is
/// told, and for five seconds at most; what is prepared is prepared behind
/// it.
fn hook(logos: &str, event: Event) -> Value {
    let command = command(logos, event);
    match event {
        Event::PreToolUse => json!({
            "matcher": TOOLS,
            "hooks": [{ "type": "command", "command": command, "timeout": 5 }],
        }),
        Event::SessionStart | Event::UserPromptSubmit => json!({
            "hooks": [{ "type": "command", "command": command, "async": true, "timeout": 600 }],
        }),
    }
}

/// Whether `command` is one written here, whichever `logos` it runs: the
/// path of a program of that name as one quoted word, and nothing but the
/// event after it. A command of anyone's that only ends alike is theirs.
fn ours(command: &Value) -> bool {
    let Some(command) = command.as_str() else {
        return false;
    };
    Event::ALL.iter().any(|event| {
        command
            .strip_suffix(&format!(" hook {}{ENDS}", event.name()))
            .and_then(|word| word.strip_prefix('\'')?.strip_suffix('\''))
            .map(|inside| (inside, inside.replace(r"'\''", "'")))
            .is_some_and(|(inside, path)| {
                quoted(&path) == format!("'{inside}'")
                    && Path::new(&path).file_name() == Some("logos".as_ref())
            })
    })
}

fn put_in(settings: &mut Value, logos: &str) -> Result<(), Failure> {
    let hooks = object(settings, "the file")?
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks = object(hooks, "`hooks`")?;
    for event in Event::ALL {
        hooks
            .entry(event.settings_name())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| not_a(event.settings_name(), "list"))?
            .push(hook(logos, event));
    }
    Ok(())
}

/// Takes out every hook written here, and what held nothing else; whether
/// there was one.
fn take_out(settings: &mut Value) -> Result<bool, Failure> {
    let settings = object(settings, "the file")?;
    let Some(hooks) = settings.get_mut("hooks") else {
        return Ok(false);
    };
    let hooks = object(hooks, "`hooks`")?;
    let mut found = false;
    for event in Event::ALL {
        let Some(groups) = hooks
            .get_mut(event.settings_name())
            .and_then(Value::as_array_mut)
        else {
            continue;
        };
        let mut taken = false;
        groups.retain_mut(|group| {
            let Some(held) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let before = held.len();
            held.retain(|one| !one.get("command").is_some_and(ours));
            let took = held.len() < before;
            taken |= took;
            !(took && held.is_empty())
        });
        found |= taken;
        if taken && groups.is_empty() {
            hooks.shift_remove(event.settings_name());
        }
    }
    if found && hooks.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok(found)
}

fn object<'a>(value: &'a mut Value, what: &str) -> Result<&'a mut Map<String, Value>, Failure> {
    value
        .as_object_mut()
        .ok_or_else(|| not_a(what, "JSON object"))
}

fn not_a(what: &str, kind: &str) -> Failure {
    failed(format!("{SETTINGS} was left as it is: {what} is no {kind}"))
}

/// Writes `settings` at `path` where it still holds `was`; what was done.
fn written(
    root: &Root,
    path: &RepoPath,
    was: Option<&str>,
    settings: &Value,
) -> Result<&'static str, Failure> {
    let mut text = serde_json::to_string_pretty(settings).map_err(failed)?;
    text.push('\n');
    let changed = || {
        failed(format!(
            "{SETTINGS} changed while it was read, so it was left as it is"
        ))
    };
    match was {
        None => match root
            .add(path, text.as_bytes(), Access::Shared)
            .map_err(failed)?
        {
            Added::Written => Ok("made"),
            Added::AlreadyThere => Err(changed()),
        },
        Some(was) if was == text => Ok("already holds them"),
        Some(was) => match root
            .replace(path, was.as_bytes(), text.as_bytes())
            .map_err(failed)?
        {
            Replaced::Written => Ok("written"),
            Replaced::Changed => Err(changed()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_is_known_as_logos_own_by_its_command_and_no_other_is() {
        for event in Event::ALL {
            assert!(ours(&json!(command("/opt/it's/logos", event))));
        }
        for theirs in [
            "echo logos hook pre-tool-use",
            "mine; '/bin/logos' hook pre-tool-use || exit 0",
            "'/bin/mine' && '/bin/logos' hook pre-tool-use || exit 0",
            "'/bin/analogos' hook pre-tool-use || exit 0",
            "'/bin/my logos' hook pre-tool-use || exit 0",
            "logos' hook pre-tool-use || exit 0",
            "' hook pre-tool-use || exit 0",
            "'/bin/logos' hook pre-tool-use || exit 0; mine",
        ] {
            assert!(!ours(&json!(theirs)), "{theirs}");
        }
        assert!(!ours(&json!("'/bin/logos' hook pre-tool-use && mine")));
        assert!(!ours(&json!(7)));
    }

    #[test]
    fn settings_of_another_shape_are_refused_and_not_written_over() {
        for mut settings in [
            json!([]),
            json!({ "hooks": [] }),
            json!({ "hooks": { "PreToolUse": {} } }),
        ] {
            assert!(put_in(&mut settings, "/bin/logos").is_err(), "{settings}");
        }
    }
}
