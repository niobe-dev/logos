// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The `logos` binary.
//!
//! This build answers nothing about a repository yet: it says its version
//! and how it is run, and refuses everything else.

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use niobe_logos_core::printable::{Shape, defuse_bytes};

/// The exit status of a run that was asked for something `logos` does not do.
const USAGE_ERROR: u8 = 2;

/// The most characters of an unknown argument shown back.
const ARGUMENT_SHOWN: usize = 200;

const HELP: &str = "\
logos: what is known about a codebase, for the agent and the engineer working in it

usage: logos [--version | --help]

This build answers nothing about a repository yet: it carries the vocabulary
facts are stated in and the checks every change to it passes.
";

/// What a run was asked for, read off its arguments.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Version,
    Help,
    /// No argument at all.
    Nothing,
    /// An argument `logos` does not know, as it was given.
    Unknown(OsString),
}

fn request(mut args: impl Iterator<Item = OsString>) -> Request {
    let Some(first) = args.next() else {
        return Request::Nothing;
    };
    match first.to_str() {
        Some("--version" | "-V") => Request::Version,
        Some("--help" | "-h") => Request::Help,
        _ => Request::Unknown(first),
    }
}

fn main() -> ExitCode {
    let (written, code) = match request(std::env::args_os().skip(1)) {
        Request::Version => (
            writeln!(io::stdout().lock(), "logos {}", env!("CARGO_PKG_VERSION")),
            ExitCode::SUCCESS,
        ),
        Request::Help => (write!(io::stdout().lock(), "{HELP}"), ExitCode::SUCCESS),
        Request::Nothing => (
            write!(io::stderr().lock(), "{HELP}"),
            ExitCode::from(USAGE_ERROR),
        ),
        // An argument is bytes from outside, and a terminal acts on an
        // escape sequence it is sent, so it is shown defused.
        Request::Unknown(argument) => (
            writeln!(
                io::stderr().lock(),
                "logos: unknown argument `{}`\n\n{HELP}",
                defuse_bytes(argument.as_encoded_bytes(), Shape::Line, ARGUMENT_SHOWN)
            ),
            ExitCode::from(USAGE_ERROR),
        ),
    };
    // A reader that stopped reading ends the run quietly, with a status that
    // says the answer did not arrive.
    match written {
        Ok(()) => code,
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::{Request, request};
    use std::ffi::OsString;

    fn asked(args: &[&str]) -> Request {
        request(args.iter().map(OsString::from))
    }

    #[test]
    fn the_first_argument_decides_what_is_asked() {
        assert_eq!(asked(&[]), Request::Nothing);
        assert_eq!(asked(&["--version"]), Request::Version);
        assert_eq!(asked(&["-V"]), Request::Version);
        assert_eq!(asked(&["--help"]), Request::Help);
        assert_eq!(asked(&["-h"]), Request::Help);
        assert_eq!(asked(&["index"]), Request::Unknown(OsString::from("index")));
    }
}
