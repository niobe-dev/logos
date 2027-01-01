// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos hooks install` and `logos hooks remove`: the git hooks that bring
//! the index up to date after a checkout, a merge, a commit or a rewrite,
//! written only on the operator's word, since they live inside the
//! repository's git directory (or where `core.hooksPath` points) and every
//! other command writes nothing there.
//!
//! A hook already there is kept beside its name as `<hook>.before-logos`,
//! renamed rather than copied so its bytes, mode and links are what they
//! were, and run first by the hook written in its place, whose exit status
//! is the one it ends with. `logos index` is run after it in the
//! background, its output thrown away, so that git never waits on Logos,
//! and not at all where the program the hook names is gone. Nothing is
//! written over: a `<hook>.before-logos` already there leaves that hook as
//! it is, and `remove` takes out only a hook that holds the mark it was
//! written with.

use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_repo::{Git, Limits, Program};

use crate::{Failure, NO_REPOSITORY, PATH_SHOWN, failed};

/// The hooks written: those git runs once the work tree or the commits
/// checked out moved.
pub(crate) const HOOKS: [&str; 4] = ["post-checkout", "post-merge", "post-commit", "post-rewrite"];

/// What a hook written here holds on its second line, by which `remove`
/// knows it as its own.
const MARK: &str = "# Written by `logos hooks install`; `logos hooks remove` takes it out and puts back the hook it runs first.";

/// What the hook that was there is renamed to, beside its name.
const BEFORE: &str = ".before-logos";

/// The most of a hook read to tell whether it is one written here, which
/// is a few hundred bytes.
const READ_MOST: u64 = 64 * 1024;

/// Which of the two was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    Install,
    Remove,
}

/// What `install` did with one hook.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Installed {
    Written,
    Chained,
    Rewritten,
    AlreadyThere,
    InTheWay(String),
}

/// What `remove` did with one hook.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Removed {
    Taken,
    PutBack,
    NotOurs,
    NotOursBeside,
    Nothing,
}

/// `logos hooks install` or `logos hooks remove`, in the repository the
/// working directory is in.
pub(crate) fn run_hooks(asked: Asked) -> Result<String, Failure> {
    let path = std::env::var_os("PATH");
    let here = std::env::current_dir().map_err(failed)?;
    let (git, root) = Git::repository(
        &here,
        path.as_deref(),
        crate::git_is_told(),
        Limits::default(),
    )
    .map_err(failed)?
    .ok_or_else(|| failed(format!("hooks are git's, and {NO_REPOSITORY}")))?;
    let dir = git.hooks(&root, Limits::default()).map_err(failed)?;
    let mut out = format!("hooks in {}:\n", shown(&dir));
    match asked {
        Asked::Install => {
            let logos = logos_run(path.as_deref())?;
            let script = script(&logos)?;
            fs::create_dir_all(&dir).map_err(failed)?;
            let mut refused = false;
            for hook in HOOKS {
                let did = install(&dir, hook, &script)
                    .map_err(|error| failed(format!("{hook}: {error}; {}", what_was_done(&out))))?;
                refused |= matches!(did, Installed::InTheWay(_));
                let _ = writeln!(out, "  {hook}  {}", installed_words(hook, &did));
            }
            let _ = writeln!(
                out,
                "each runs `{} index` in the background once git is done, and nothing where that program is gone",
                defuse(&logos, Shape::Line, PATH_SHOWN)
            );
            match refused {
                false => Ok(out),
                true => Err(Failure {
                    done: out,
                    why: "a hook was left as it is: what is in the way is not logos' to move"
                        .to_owned(),
                }),
            }
        }
        Asked::Remove => {
            for hook in HOOKS {
                let did = remove(&dir, hook)
                    .map_err(|error| failed(format!("{hook}: {error}; {}", what_was_done(&out))))?;
                let _ = writeln!(out, "  {hook}  {}", removed_words(hook, &did));
            }
            Ok(out)
        }
    }
}

fn what_was_done(out: &str) -> String {
    match out.lines().count() {
        0 | 1 => "nothing was changed before it".to_owned(),
        _ => format!(
            "before it: {}",
            out.lines().skip(1).collect::<Vec<_>>().join(";")
        ),
    }
}

fn shown(path: &Path) -> String {
    defuse(&path.to_string_lossy(), Shape::Line, PATH_SHOWN)
}

/// The `logos` a hook runs: the one the absolute entries of `PATH` find,
/// as a command typed in a terminal would, so that a binary installed again
/// under the same name is the one run; this one where `PATH` finds none.
pub(crate) fn logos_run(path: Option<&std::ffi::OsStr>) -> Result<String, Failure> {
    let program = match Program::find("logos", path) {
        Some(found) => found.program().to_path_buf(),
        None => std::env::current_exe().map_err(failed)?,
    };
    program
        .into_os_string()
        .into_string()
        .map_err(|_| failed("the logos binary's path is not UTF-8, which a hook cannot name"))
}

/// The hook written for every name: it runs the hook kept beside it first,
/// with git's arguments and standard input, then `logos index` in the
/// background with nothing of git's environment that would point it at
/// another repository, and ends with the first hook's exit status.
fn script(logos: &str) -> Result<String, Failure> {
    if logos.chars().any(char::is_control) {
        return Err(failed(
            "the logos binary's path holds a control character, which a hook will not name",
        ));
    }
    Ok(format!(
        "#!/bin/sh\n\
         {MARK}\n\
         status=0\n\
         if [ -x \"$0{BEFORE}\" ]; then\n\
         \x20   \"$0{BEFORE}\" \"$@\" || status=$?\n\
         fi\n\
         logos={}\n\
         if [ -x \"$logos\" ]; then\n\
         \x20   (\n\
         \x20       unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
         GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES\n\
         \x20       \"$logos\" index </dev/null >/dev/null 2>&1 &\n\
         \x20   )\n\
         fi\n\
         exit \"$status\"\n",
        quoted(logos)
    ))
}

/// `text` as one word of `sh`, in single quotes.
pub(crate) fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn install(dir: &Path, hook: &str, script: &str) -> io::Result<Installed> {
    let path = dir.join(hook);
    let kept = dir.join(format!("{hook}{BEFORE}"));
    if let Some(ours) = ours(&path)? {
        if ours == script.as_bytes() {
            return Ok(Installed::AlreadyThere);
        }
        replace(dir, hook, script)?;
        return Ok(Installed::Rewritten);
    }
    if fs::symlink_metadata(&kept).is_ok() {
        return Ok(Installed::InTheWay(format!("{hook}{BEFORE}")));
    }
    let chained = match fs::symlink_metadata(&path) {
        Ok(found) if found.is_dir() => return Ok(Installed::InTheWay(hook.to_owned())),
        Ok(_) => {
            fs::rename(&path, &kept)?;
            true
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    match write_new(&path, script) {
        Ok(()) => Ok(match chained {
            true => Installed::Chained,
            false => Installed::Written,
        }),
        Err(error) => {
            if chained {
                let _ = fs::rename(&kept, &path);
            }
            Err(error)
        }
    }
}

fn remove(dir: &Path, hook: &str) -> io::Result<Removed> {
    let path = dir.join(hook);
    let kept = dir.join(format!("{hook}{BEFORE}"));
    let beside = fs::symlink_metadata(&kept).is_ok();
    match (ours(&path)?.is_some(), beside) {
        (true, true) => {
            fs::rename(&kept, &path)?;
            Ok(Removed::PutBack)
        }
        (true, false) => {
            fs::remove_file(&path)?;
            Ok(Removed::Taken)
        }
        (false, true) => Ok(Removed::NotOursBeside),
        (false, false) => match fs::symlink_metadata(&path) {
            Ok(_) => Ok(Removed::NotOurs),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Removed::Nothing),
            Err(error) => Err(error),
        },
    }
}

/// The bytes of the hook at `path` where it is a regular file written
/// here, read no further than [`READ_MOST`]; `None` for anything else,
/// a link included.
fn ours(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_file() => {}
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(READ_MOST).read_to_end(&mut bytes)?;
    let marked = bytes
        .split(|byte| *byte == b'\n')
        .nth(1)
        .is_some_and(|line| line == MARK.as_bytes());
    Ok(marked.then_some(bytes))
}

/// Writes `script` at `path`, which must not be there yet, as a program.
fn write_new(path: &Path, script: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(path)?;
    file.write_all(script.as_bytes())?;
    file.sync_all()
}

/// Writes `script` over a hook written here, through a copy beside it
/// renamed into place, so a failed write leaves the old one.
fn replace(dir: &Path, hook: &str, script: &str) -> io::Result<()> {
    let staged: PathBuf = dir.join(format!(".{hook}.logos-new"));
    let _ = fs::remove_file(&staged);
    write_new(&staged, script)?;
    fs::rename(&staged, dir.join(hook)).inspect_err(|_| {
        let _ = fs::remove_file(&staged);
    })
}

fn installed_words(hook: &str, did: &Installed) -> String {
    match did {
        Installed::Written => "written".to_owned(),
        Installed::Chained => {
            format!("written, running the hook that was there first, kept as {hook}{BEFORE}")
        }
        Installed::Rewritten => "written again, to run the logos named below".to_owned(),
        Installed::AlreadyThere => "already in place".to_owned(),
        Installed::InTheWay(what) => format!("not written: {what} is in the way"),
    }
}

fn removed_words(hook: &str, did: &Removed) -> String {
    match did {
        Removed::Taken => "taken out".to_owned(),
        Removed::PutBack => "taken out, the hook that was there put back".to_owned(),
        Removed::NotOurs => "not written by logos, left as it is".to_owned(),
        Removed::NotOursBeside => {
            format!("not written by logos, left as it is, and {hook}{BEFORE} beside it left too")
        }
        Removed::Nothing => "none there".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_a_quote_is_one_word_of_sh() {
        assert_eq!(quoted("/opt/it's/logos"), r"'/opt/it'\''s/logos'");
    }

    #[test]
    fn the_hook_carries_its_mark_on_its_second_line_and_names_logos_quoted() {
        let script = script("/usr/local/bin/logos").expect("a plain path is named");

        let lines: Vec<&str> = script.lines().collect();
        assert_eq!(lines.first(), Some(&"#!/bin/sh"));
        assert_eq!(lines.get(1), Some(&MARK));
        assert!(
            script.contains("logos='/usr/local/bin/logos'\n"),
            "{script}"
        );
        assert!(script.ends_with("exit \"$status\"\n"), "{script}");
    }

    #[test]
    fn a_path_holding_a_control_character_is_refused() {
        assert!(script("/tmp/a\nb/logos").is_err());
    }
}
