// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The `logos` binary.
//!
//! It indexes the repository it is run in, says what the index covers,
//! shows the links between the parts at one level of it, and records the
//! decisions made about them on the parts they are about.

mod answering;
mod attention_command;
mod claims;
mod deciding;
mod drawing;
mod driving;
mod finding;
mod graph_command;
mod history_command;
mod hooking;
mod naming;
mod node_command;
mod origin;
mod proofs_command;
mod proving;
mod reading_command;
mod registering;
mod serving;
mod sessioning;
mod shown;
mod structure_command;
mod telling;
mod withdrawing;

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use niobe_logos_cli::graph::{self, Graph, Loaded};
use niobe_logos_cli::{attention, cache, history, indexing, languages, precise};
use niobe_logos_core::printable::{Shape, defuse, defuse_bytes};
use niobe_logos_core::{Link, NodeId, RepoPath};
use niobe_logos_index::{Generated, Index, Snapshot, Unread};
use niobe_logos_repo::{Git, Limits, Program};
use niobe_logos_syntax::{Indexer, Joins, Language, Languages};

/// The exit status of a run that was asked for something `logos` does not do.
const USAGE_ERROR: u8 = 2;

/// The most characters of an unknown argument shown back.
const ARGUMENT_SHOWN: usize = 200;

/// The exit status of a run that was asked for something it could not do.
const FAILED: u8 = 1;

/// The most files lying over the commit `status` names one by one.
const OVERLAID_SHOWN: usize = 20;

/// The most parts a link passed through `links` names one by one.
const PASSED_SHOWN: usize = 5;

/// The most bytes of a path or a reason `status` shows.
const PATH_SHOWN: usize = 300;

const HELP: &str = "\
logos: what is known about a codebase, for the agent and the engineer working in it

usage: logos <command>

commands:
  index      read the repository logos is run in, or the folder where it is
             in none, into the index, or bring the index up to date: a file is
             read only where it changed, and parsed only where its content was
             never parsed before
  index --precise
             the same, then run each language's compiler over the repository
             and keep what it resolved: calls through traits, generics and
             re-exports. rust-analyzer, for Rust, builds the code with cargo,
             and so runs code the repository holds: its build scripts
             (build.rs), its procedural macros, and what its
             .cargo/config.toml names, a rustc-wrapper among them. Ask for it
             only in a repository you would build. It takes a minute or more
             and gigabytes of memory on a large workspace. scip-python, for
             Python, scip-typescript, for TypeScript and JavaScript, and
             scip-go, for Go, read the code and run none of it, scip-go on
             the Go installed and never a toolchain a go.mod asks for; scip-java,
             for Java, compiles it with the JDK's javac and nothing of the
             project's on its classpath, running no Maven or Gradle build;
             scip-clang, for C and C++, compiles it with the clang on PATH
             from a compile database written from the files' paths, never
             the repository's own; scip-dotnet, for C#, compiles it with the
             .NET SDK from a project written from the files' paths, with no
             package restored and none of the repository's projects or
             build files read; an added language's, the program its
             description names, as it says.
             Each runs only when asked for here
  languages  list the languages read: those built in, and those added in the
             user's config directory, each as a description and the
             WebAssembly build of its tree-sitter grammar, naming the
             indexer its uses are joined by, with every file there that is
             not read and why
  status     bring the index up to date, as every question does, and say what
             it covers: the commit, the files read, the files lying over the
             commit and the files not read
  links [<path>]
             the links between the folders, files and parts directly under
             <path>, the repository's root where none is given: how many uses
             each stands for, how many the compiler resolved, and the module a
             link passes through where every use names one
  decide <what> [--about <part>] [--why <text>] [--turned-down <text>]...
         [--rule <text> [--test <name> | --proof <path>]]
         [--supersedes <record>] [--private]
             record a decision on the part it is about: <part> is a symbol, a
             path or <path>:<line>, and the decision lands on the narrowest part
             holding it; with no --about it lands on the parts the uncommitted
             change touches, and with nothing changed on the repository's root.
             It is kept under .logos/records/, committed with the code, or with
             --private on this machine alone. A record is never changed: a
             correction is a new decision that --supersedes the old one
  withdraw <record> [--why <text>]
             take a decision back with nothing decided in its place: <record>
             is the digits `logos decisions` shows, its hash or its file's
             name. Where no commit holds the record nor is about to, its file
             is deleted; where one does, or it is staged for one, the file
             stays as it is and a withdrawal is recorded beside it, committed
             with the code. Either way the decision is listed and counted no
             more, and one it had superseded stands again, unless another
             superseded this one since. No agent is given a tool that does this
  node [<part>] [--json]
             one part read through each facet: the parts under it and its
             links, its decisions, the code changes git and the agents made,
             the tokens spent on it and the code-proof reports on it. <part>
             is a path, a symbol, a path:line for the narrowest part holding
             that line, or a name; a name several parts carry lists them.
             --json gives the answer an agent's node tool is given, in the
             shape schema/answers.schema.json publishes
  graph [<part>] [--json]
             the parts directly under <part>, the repository's root where none
             is given, and the links between them, drawn in box characters
             with a part above the parts it uses wherever the links allow, or
             as the matrix of their uses where no picture keeps every line
             clear of the others and of the boxes. --json gives the level an
             agent's graph tool is given and, beside it, each box's place and
             size in cells and each line's route, or the matrix
  structure [<component>...] [--json]
             what the repository is made of, above its files and folders: its
             components and the uses between the code they hold, drawn as
             `graph` draws a level, or what <component> is made of, named
             after those it is in. The components are the ones
             .logos/structure.toml names, each with what it is for; where
             there is none, the packages the manifests name, and inside one
             its modules, put into groups by the uses between them where
             they are many. Tests, benchmarks, examples and fixtures are
             counted and their uses left out. What the file says that no
             longer fits the code is said under the picture. --json gives
             the shape schema/answers.schema.json publishes
  card <part> [--json]
             what <part> is — its kind, where it is written, its signature as
             written — and the parts that use it, the most first, the first
             five named and the rest counted. Each line ends in where its fact
             came from, and the card says whether a compiler read it all as it
             is now or why it is a best effort. Parameters are not read
  find <text> [--json]
             the parts whose names hold <text>, case ignored, a name that is
             <text> first, then one that opens with it; the first fifty listed
             and the rest counted. Then the decisions in force that hold it in
             what was decided, why, what was turned down or the rule set,
             yours first, twenty listed and the rest counted: each with the
             words around it, the part it is on, how that part stands now and
             whose the decision is
  refs <part> [--json]
             every use of <part> and the parts under it from outside it,
             where each is written, by path and line: who uses it, how, and
             whether a compiler resolved it; the first two hundred listed and
             the rest counted. --json for these three gives the shape
             schema/answers.schema.json publishes
  decisions [<part>]
             the decisions on <part>, the repository's root where none is
             given, and on everything under it, counted by the parts under it
  history [<part>]
             the commits that changed <part> and the parts under it, newest
             first: when, the type of work, the lines added and removed there,
             who and the subject, with the decisions on them among the commits
             by when they were recorded and those withdrawn by when they were.
             The newest 5,000 commits are read,
             merges left out, a rename or a moved item followed to its place now
  attention [<part>]
             the tokens each model spent on <part>, the repository's root
             where none is given, and on each part under it, the most first:
             input, output, cache writes and cache reads, each turn's shared
             among the places its calls worked on, read from Niobe's store in
             the repository and the claude CLI's own transcripts, with what
             no turn tied to code
  proofs [<part>]
             the reports code-proof left in .code-proof/breeze/ on <part>, the
             repository's root where none is given, and on each part under
             it: the function each checked, the outcome, whether the function
             still reads as the run read it, the rule as the run quoted it and
             what it left unchecked, and the commit that brought the report.
             A report is the agent's check of its own encoding of the code,
             never a proof of the code itself
  init [--user]
             lay out .logos/records/, say whether a remote is on a host that
             serves public repositories, where the records may be public, and
             register `logos mcp` for the repository: in .mcp.json for Claude
             Code, in .codex/config.toml for Codex, and the request to record
             decisions in AGENTS.md, since Codex shows the model no server's
             instructions. With --user it is registered for the user instead,
             through `claude mcp add -s user` and `codex mcp add`
  hooks install
             write git hooks that bring the index up to date in the
             background after a checkout, a merge, a commit or a rewrite
             (post-checkout, post-merge, post-commit, post-rewrite), in the
             directory git runs hooks from. Every question brings the index
             up to date anyway; the hooks only do it before one is asked. A
             hook already there is kept as <hook>.before-logos and run first,
             its exit status the one git sees; one kept so already is never
             written over. Nothing else logos does writes under .git
  hooks remove
             take out the hooks logos wrote, putting back the ones they ran
             first byte for byte, and leave any other hook as it is
  hooks install --agent
             have Claude Code hand its agent the decisions on a file here, and
             on what holds it, with the result of a call that opens that file:
             each once a session, quoted, with whose it is and whether its
             code changed since. No call is refused, each waits five seconds
             at most, and a file with no decision on it adds nothing. The
             hooks are written in
             .claude/settings.local.json, which is yours alone: keep it out of
             commits
  hooks remove --agent
             take those hooks out, and leave any other as it is
  hook <event>
             what those hooks run: pre-tool-use, session-start or
             user-prompt-submit, its event read as JSON on standard input
  mcp        serve the Model Context Protocol on standard input and output, for
             an agent's harness to start: the tools decide, node and graph
  serve      the same answers as JSON-RPC 2.0 lines on standard input and
             output, for a program driving an agent; its decide also takes who
             decided, its withdraw takes a decision back as the command does,
             and its marks name the lines of a file's parts each
             decision stands on, for an editor (schema/serve.schema.json)
  --version  print the version
  --help     print this

The index is a cache in the user's cache directory (LOGOS_CACHE_DIR, else
XDG_CACHE_HOME, else ~/Library/Caches on macOS and ~/.cache elsewhere), never in
the repository; removing it loses nothing, and rust-analyzer's build is kept
there too. Private records are kept in the user's data directory (LOGOS_DATA_DIR,
else XDG_DATA_HOME, else ~/Library/Application Support on macOS and
~/.local/share elsewhere). Rust, Python, TypeScript, JavaScript, Go, Java,
Kotlin, Swift, Objective-C, C, C++, C# and PHP files, Protocol Buffers and
GraphQL schemas, the objects SQL creates and Prisma's models, and MDX pages, are read; `index --precise` runs rust-analyzer for
Rust, which builds the code and so runs its build scripts, procedural macros and
.cargo/config.toml, scip-python for Python, scip-typescript for
TypeScript and JavaScript and scip-go for Go, which read it and run none of it,
scip-java for Java, which compiles it with javac alone, scip-java for Kotlin
again, with its Kotlin analysis and the classes javac built of the Java,
scip-clang for C and C++, which compiles it with clang, and scip-dotnet for C#,
which compiles it with the .NET SDK. A link from a Rust or Python file changed
since its compiler last ran, or never compiled, is read from the text alone,
and says best effort; a TypeScript, JavaScript, Go, Java, Kotlin, C, C++ or C#
file's links come from its compiler alone, a Java call of a Kotlin function
joined as a best effort; Swift's, Objective-C's, PHP's, SQL's and Prisma's parts and the
schemas' are read with no compiler and make no links of their own, an MDX
page's imports and the components its sections use are joined by path as a
best effort, an HTTP
request a script or a Feign client writes is joined as a best effort to the
Python, script, Go, Rust, Java or Kotlin handler serving its method and path,
a Java or Kotlin native method is joined as a best effort to the function
its JNI name names, a file generated from a
schema (.pb.go, _pb2.py, __generated__/) is counted as the schema's and not
read, a use its compiler resolves into one generated from a Protobuf schema
the repository holds joined as a best effort to the schema's part, and a .m
file of MATLAB is counted as unread.

A language Logos is not built with is added in the user's config directory
(LOGOS_CONFIG_DIR, else XDG_CONFIG_HOME, else ~/.config, under logos/languages):
a description and the WebAssembly build of its tree-sitter grammar, whose
files' parts are then read, with no uses and no compiler. A repository cannot
add one.
";

/// What a run was asked for, read off its arguments.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Version,
    Help,
    Index {
        /// Whether the compiler tier is run too.
        precise: bool,
    },
    Status,
    /// The languages read, built in and added.
    Languages,
    /// The links under a path, the root where none is given.
    Links(Option<OsString>),
    /// A decision to record.
    Decide(Box<deciding::Decide>),
    /// A decision to take back.
    Withdraw(Box<niobe_logos_proto::ask::Withdraw>),
    /// The decisions on a part and under it, the root where none is given.
    Decisions(Option<OsString>),
    /// The commits on a part and under it, the root where none is given.
    History(Option<OsString>),
    /// The attention a part and the parts under it had, the root where none
    /// is given.
    Attention(Option<OsString>),
    /// The code-proof reports on a part and under it, the root where none
    /// is given.
    Proofs(Option<OsString>),
    /// A part through each facet, as text or as JSON.
    Node {
        part: Option<OsString>,
        json: bool,
    },
    /// A level drawn, as text or as JSON.
    Graph {
        part: Option<OsString>,
        json: bool,
    },
    /// A level of what the repository is made of drawn, inside the
    /// components named from the top down, as text or as JSON.
    Structure {
        at: Vec<OsString>,
        json: bool,
    },
    /// What a part is and who uses it, as text or as JSON.
    Card {
        part: OsString,
        json: bool,
    },
    /// The parts whose names hold a text, as text or as JSON.
    Find {
        text: OsString,
        json: bool,
    },
    /// Every use of a part, where it is written, as text or as JSON.
    Refs {
        part: OsString,
        json: bool,
    },
    /// The shared records laid out and the MCP server registered: with the
    /// user's harnesses where `user`, else in the repository's files.
    Init {
        user: bool,
    },
    /// The git hooks that keep the index current written, or taken out.
    Hooks(hooking::Asked),
    /// The hooks Claude Code runs `logos hook` by written, or taken out.
    AgentHooks(hooking::Asked),
    /// What Claude Code runs at an event; none where it names one there is
    /// not.
    Hook(Option<telling::Event>),
    /// The Model Context Protocol served on standard input and output.
    Mcp,
    /// The same answers served as JSON-RPC lines, for a program driving an
    /// agent.
    Serve,
    /// A command given without what it needs, said in these words.
    Needs(&'static str),
    /// No argument at all.
    Nothing,
    /// An argument `logos` does not know, as it was given.
    Unknown(OsString),
}

fn request(mut args: impl Iterator<Item = OsString>) -> Request {
    let Some(first) = args.next() else {
        return Request::Nothing;
    };
    if first == "node" {
        let (part, json) = match part_and_json(args) {
            Ok(asked) => asked,
            Err(extra) => return Request::Unknown(extra),
        };
        return Request::Node { part, json };
    }
    if first == "graph" {
        let (part, json) = match part_and_json(args) {
            Ok(asked) => asked,
            Err(extra) => return Request::Unknown(extra),
        };
        return Request::Graph { part, json };
    }
    if first == "structure" {
        let (flags, at): (Vec<OsString>, Vec<OsString>) = args.partition(|arg| arg == "--json");
        return match flags
            .get(1)
            .or_else(|| at.iter().find(|name| is_flag(name)))
        {
            Some(extra) => Request::Unknown(extra.clone()),
            None => Request::Structure {
                at,
                json: !flags.is_empty(),
            },
        };
    }
    if first == "card" || first == "find" || first == "refs" {
        return reading_request(&first, args);
    }
    if first == "hook" {
        // Never a usage error, whose exit status is the one that has Claude
        // Code hold the call it ran the hook for.
        let event = args.next().and_then(|event| telling::Event::named(&event));
        return Request::Hook(event.filter(|_| args.next().is_none()));
    }
    if first == "hooks" {
        return hooks_request(args);
    }
    if first == "decide" {
        return match deciding::parse(args) {
            Ok(asked) => Request::Decide(Box::new(asked)),
            Err(deciding::Refused::Argument(argument)) => Request::Unknown(argument),
            Err(deciding::Refused::Missing) => Request::Needs("decide needs what was decided"),
        };
    }
    if first == "withdraw" {
        return match withdrawing::parse(args) {
            Ok(asked) => Request::Withdraw(Box::new(asked)),
            Err(deciding::Refused::Argument(argument)) => Request::Unknown(argument),
            Err(deciding::Refused::Missing) => {
                Request::Needs("withdraw needs the record it takes back")
            }
        };
    }
    let second = args.next();
    if let Some(third) = args.next() {
        return Request::Unknown(third);
    }
    match (first.to_str(), second) {
        (Some("--version" | "-V"), None) => Request::Version,
        (Some("--help" | "-h"), None) => Request::Help,
        (Some("index"), None) => Request::Index { precise: false },
        (Some("index"), Some(flag)) if flag == "--precise" => Request::Index { precise: true },
        (Some("index"), Some(flag)) if flag == "--help" || flag == "-h" => Request::Help,
        (Some("status"), None) => Request::Status,
        (Some("languages"), None) => Request::Languages,
        (Some("links"), path) => Request::Links(path),
        (Some("decisions"), path) => Request::Decisions(path),
        (Some("history"), path) => Request::History(path),
        (Some("attention"), path) => Request::Attention(path),
        (Some("proofs"), path) => Request::Proofs(path),
        (Some("init"), None) => Request::Init { user: false },
        (Some("init"), Some(flag)) if flag == "--user" => Request::Init { user: true },
        (Some("mcp"), None) => Request::Mcp,
        (Some("serve"), None) => Request::Serve,
        (
            Some(
                "--version" | "-V" | "--help" | "-h" | "index" | "status" | "languages" | "init"
                | "mcp" | "serve",
            ),
            Some(extra),
        ) => Request::Unknown(extra),
        _ => Request::Unknown(first),
    }
}

/// `hooks`'s arguments: what is asked, and whose hooks are meant.
fn hooks_request(mut args: impl Iterator<Item = OsString>) -> Request {
    let asked = match args.next() {
        None => return Request::Needs("hooks needs install or remove"),
        Some(asked) if asked == "install" => hooking::Asked::Install,
        Some(asked) if asked == "remove" => hooking::Asked::Remove,
        Some(other) => return Request::Unknown(other),
    };
    match (args.next(), args.next()) {
        (None, _) => Request::Hooks(asked),
        (Some(flag), None) if flag == "--agent" => Request::AgentHooks(asked),
        (Some(flag), Some(extra)) if flag == "--agent" => Request::Unknown(extra),
        (Some(extra), _) => Request::Unknown(extra),
    }
}

/// Whether an argument is written as a flag.
fn is_flag(arg: &OsStr) -> bool {
    arg.to_str().is_some_and(|arg| arg.starts_with('-'))
}

/// `card`'s, `find`'s or `refs`'s arguments, each of which needs the part
/// or the text it reads.
fn reading_request(command: &OsString, args: impl Iterator<Item = OsString>) -> Request {
    let (asked, json) = match part_and_json(args) {
        Ok(asked) => asked,
        Err(extra) => return Request::Unknown(extra),
    };
    match (command.to_str(), asked) {
        (Some("card"), Some(part)) => Request::Card { part, json },
        (Some("find"), Some(text)) => Request::Find { text, json },
        (Some("refs"), Some(part)) => Request::Refs { part, json },
        (Some("find"), None) => Request::Needs("find needs the text a name holds"),
        (Some("card"), None) => Request::Needs("card needs the part it is of"),
        _ => Request::Needs("refs needs the part whose uses it lists"),
    }
}

/// `node`'s, `graph`'s and the reading commands' arguments: a part and `--json`, each at most
/// once, in either order; the first argument past those otherwise.
fn part_and_json(
    args: impl Iterator<Item = OsString>,
) -> Result<(Option<OsString>, bool), OsString> {
    let mut part = None;
    let mut json = false;
    for arg in args {
        if arg == "--json" && !json {
            json = true;
        } else if part.is_none() && arg != "--json" {
            part = Some(arg);
        } else {
            return Err(arg);
        }
    }
    Ok((part, json))
}

fn main() -> ExitCode {
    let (written, code) = match request(std::env::args_os().skip(1)) {
        Request::Version => (
            writeln!(io::stdout().lock(), "logos {}", env!("CARGO_PKG_VERSION")),
            ExitCode::SUCCESS,
        ),
        Request::Help => (write!(io::stdout().lock(), "{HELP}"), ExitCode::SUCCESS),
        Request::Index { precise } => answered(run_index(precise)),
        Request::Status => answered(run_status()),
        Request::Languages => answered(Ok(run_languages())),
        Request::Links(path) => answered(run_links(path.as_deref())),
        Request::Decide(asked) => answered(deciding::run_decide(&asked)),
        Request::Withdraw(asked) => answered(withdrawing::run_withdraw(&asked)),
        Request::Decisions(part) => answered(deciding::run_decisions(part.as_deref())),
        Request::History(part) => answered(history_command::run_history(part.as_deref())),
        Request::Attention(part) => answered(attention_command::run_attention(part.as_deref())),
        Request::Proofs(part) => answered(proofs_command::run_proofs(part.as_deref())),
        Request::Node { part, json } => answered(node_command::run_node(part.as_deref(), json)),
        Request::Graph { part, json } => answered(graph_command::run_graph(part.as_deref(), json)),
        Request::Structure { at, json } => answered(structure_command::run_structure(&at, json)),
        Request::Card { part, json } => answered(reading_command::run_card(&part, json)),
        Request::Find { text, json } => answered(reading_command::run_find(&text, json)),
        Request::Refs { part, json } => answered(reading_command::run_refs(&part, json)),
        Request::Init { user } => answered(deciding::run_init(match user {
            true => registering::Scope::User,
            false => registering::Scope::Project,
        })),
        Request::Hooks(asked) => answered(hooking::run_hooks(asked)),
        Request::AgentHooks(asked) => answered(telling::run_agent_hooks(asked)),
        Request::Hook(Some(event)) => answered(telling::run_hook(event)),
        Request::Hook(None) => answered(Err(failed(
            "hook needs pre-tool-use, session-start or user-prompt-submit",
        ))),
        Request::Mcp => answered(serving::run_mcp()),
        Request::Serve => answered(serving::run_serve()),
        Request::Needs(what) => (
            writeln!(io::stderr().lock(), "logos: {what}\n\n{HELP}"),
            ExitCode::from(USAGE_ERROR),
        ),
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

/// A run's answer written to standard output, or its failure to standard
/// error, with the status each ends with; a run that did part of what it
/// was asked writes what it did and then why it did no more.
fn answered(answer: Result<String, Failure>) -> (io::Result<()>, ExitCode) {
    match answer {
        Ok(text) => (write!(io::stdout().lock(), "{text}"), ExitCode::SUCCESS),
        Err(Failure { done, why }) => {
            let written = write!(io::stdout().lock(), "{done}")
                .and_then(|()| writeln!(io::stderr().lock(), "logos: {why}"));
            (written, ExitCode::from(FAILED))
        }
    }
}

/// Why a command could not be carried out, in words for the person who
/// ran it, and what it did before it stopped.
#[derive(Debug)]
struct Failure {
    done: String,
    why: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

fn failed(error: impl fmt::Display) -> Failure {
    Failure {
        done: String::new(),
        why: defuse(&error.to_string(), Shape::Line, 2 * PATH_SHOWN),
    }
}

/// What is said where only git could answer and there is no repository.
const NO_REPOSITORY: &str = "there is no git repository here";

/// The repository logos runs in, the index it is kept in, and the
/// languages it is read in.
struct Place {
    /// None in a folder that is in no git repository.
    git: Option<Git>,
    root: PathBuf,
    cache: PathBuf,
    index: Index,
    languages: Languages,
    /// The files in the user's languages directory not read as a
    /// language, and the languages left out of the set.
    refused_languages: usize,
}

/// Whether the environment names the repository git answers for, which git
/// then looks nowhere else for.
fn git_is_told() -> bool {
    ["GIT_DIR", "GIT_WORK_TREE"]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

/// Where logos runs: the repository the working directory is in, or that
/// directory itself where it is in none.
fn place() -> Result<Place, Failure> {
    let here = std::env::current_dir().map_err(failed)?;
    let path = std::env::var_os("PATH");
    let (git, top) = match Git::repository(&here, path.as_deref(), git_is_told(), Limits::default())
        .map_err(failed)?
    {
        Some((git, top)) => (Some(git), top),
        None => (None, here),
    };
    let root = std::fs::canonicalize(&top).map_err(failed)?;
    let cache = cache::of_this_process().map_err(failed)?;
    cache::outside(&cache, &root).map_err(failed)?;
    let index = Index::open(&cache).map_err(failed)?;
    let (languages, refused_languages) = languages_now();
    Ok(Place {
        git,
        root,
        cache,
        index,
        languages,
        refused_languages,
    })
}

/// The languages read: those built in and those the user's languages
/// directory adds as it is now, and how many files there are not read as a
/// language or left out of the set.
fn languages_now() -> (Languages, usize) {
    let added = added_languages();
    let refused = added.refused.len();
    let (languages, left_out) = Languages::built_in_and(
        added
            .described
            .into_iter()
            .map(|(_, language)| language)
            .collect(),
    );
    (languages, refused.saturating_add(left_out.len()))
}

/// The languages the user added, and the files in their directory that
/// were not read as one; where there is no config directory, none, and
/// why.
fn added_languages() -> languages::Read {
    match languages::of_this_process() {
        Ok(config) => languages::read(&config.join(languages::LANGUAGES)),
        Err(error) => languages::Read {
            described: Vec::new(),
            refused: vec![(String::new(), error.to_string())],
        },
    }
}

/// A language the user added, as `languages` lists it.
struct Added {
    file: String,
    name: String,
    extensions: String,
    grammar: String,
    compiled_in: u128,
    /// The indexer its description names, and how a use it names joins a
    /// part, in words; empty where it names none.
    indexer: String,
}

/// Every language read, built in and added, each added one's grammar
/// compiled so that one that cannot be is said here rather than on every
/// file of it; and every file in the user's directory not read, and why.
fn run_languages() -> String {
    let directory = languages::of_this_process().map(|config| config.join(languages::LANGUAGES));
    let added = added_languages();
    let mut out = format!(
        "built in   {}\n",
        Languages::built_in()
            .iter()
            .map(Language::name)
            .collect::<Vec<_>>()
            .join(", ")
    );
    match &directory {
        Ok(directory) => out.push_str(&format!("added in   {}\n", shown(directory))),
        Err(_) => out.push_str("added in   no directory\n"),
    }
    let mut refused: Vec<(String, String)> = added.refused;
    let mut rows: Vec<Added> = Vec::new();
    let mut compiled = Vec::new();
    for (file, language) in added.described {
        let started = Instant::now();
        let description = language.description();
        match language.load() {
            Ok(()) => {
                let extensions: Vec<String> = description
                    .extensions()
                    .iter()
                    .map(|extension| format!(".{extension}"))
                    .collect();
                rows.push(Added {
                    file,
                    name: description.name().to_owned(),
                    extensions: extensions.join(" "),
                    grammar: description.grammar().to_owned(),
                    compiled_in: started.elapsed().as_millis(),
                    indexer: description.indexer().map_or_else(String::new, |indexing| {
                        let joins = match indexing.joins() {
                            Joins::Name => "by name",
                            Joins::Place => "by place",
                        };
                        format!(", indexer {} joining {joins}", indexing.program())
                    }),
                });
                compiled.push(language);
            }
            Err(why) => refused.push((
                file,
                format!(
                    "its grammar {} cannot be compiled: {why}",
                    description.grammar()
                ),
            )),
        }
    }
    let (_, left_out) = Languages::built_in_and(compiled);
    for row in &rows {
        match left_out.iter().find(|refusal| refusal.language == row.name) {
            Some(refusal) => refused.push((row.file.clone(), refusal.to_string())),
            None => out.push_str(&format!(
                "  {}  {}  {}, grammar {}, compiled in {} ms{}\n",
                defuse(&row.name, Shape::Line, PATH_SHOWN),
                defuse(&row.extensions, Shape::Line, PATH_SHOWN),
                defuse(&row.file, Shape::Line, PATH_SHOWN),
                defuse(&row.grammar, Shape::Line, PATH_SHOWN),
                row.compiled_in,
                defuse(&row.indexer, Shape::Line, 2 * PATH_SHOWN)
            )),
        }
    }
    if rows.is_empty() && refused.is_empty() {
        out.push_str("  none\n");
    }
    for (file, why) in refused {
        let file = match file.is_empty() {
            true => "the directory".to_owned(),
            false => file,
        };
        out.push_str(&format!(
            "  not read: {}: {}\n",
            defuse(&file, Shape::Line, PATH_SHOWN),
            defuse(&why, Shape::Line, 2 * PATH_SHOWN)
        ));
    }
    out
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_nanos()).unwrap_or(i64::MAX)
        })
}

fn shown(path: &Path) -> String {
    defuse_bytes(path.as_os_str().as_encoded_bytes(), Shape::Line, PATH_SHOWN)
}

fn run_index(precise: bool) -> Result<String, Failure> {
    let started = Instant::now();
    let mut place = place()?;
    let mut syntax = index_syntax(&mut place, started)?;
    syntax.push_str(&read_history(&mut place)?);
    syntax.push_str(&read_attention(&mut place)?);
    match precise {
        false => Ok(syntax),
        true => run_precise(&mut place, syntax),
    }
}

/// The syntax tier's index brought up to date, and what it did in words.
fn index_syntax(place: &mut Place, started: Instant) -> Result<String, Failure> {
    let listed = indexing::ask(place.git.as_ref(), &place.root).map_err(failed)?;
    let report = index_listed(place, &listed)?;
    let commit = match (&listed.head, &place.git) {
        (Some(head), _) => format!(
            "commit {head}, {} of the files lying over it",
            report.overlaid
        ),
        (None, Some(_)) => {
            format!(
                "no commit yet, {} of the files lying over it",
                report.overlaid
            )
        }
        (None, None) => format!(
            "no git repository: its files read from the folder{}",
            match listed.unopened {
                0 => String::new(),
                unopened => format!(", {unopened} of its folders not opened"),
            }
        ),
    };
    Ok(format!(
        "indexed {}\n  {} of {} listed: {} parsed, {} found in the index, {} unchanged, {} not read\n{}{}{}  {commit}\n  index {}, {} ms\n",
        shown(&place.root),
        claimed(
            report
                .by_language
                .iter()
                .map(|(name, count)| (name.as_str(), *count))
        ),
        report.listed,
        report.parsed,
        report.reused,
        report.unchanged,
        report.skipped,
        match report.unread.is_empty() {
            true => String::new(),
            false => format!("  unread: {}\n", unread_counted(&report.unread)),
        },
        match report.generated.is_empty() {
            true => String::new(),
            false => format!(
                "  generated: {}, counted as their schema's and not read\n",
                generated_counted(&report.generated)
            ),
        },
        match place.refused_languages {
            0 => String::new(),
            refused =>
                format!("  {refused} of the languages added not read: `logos languages` says why\n"),
        },
        shown(place.index.path()),
        started.elapsed().as_millis()
    ))
}

/// The index brought up to date with the files git `listed`.
fn index_listed(place: &mut Place, listed: &indexing::Listed) -> Result<indexing::Report, Failure> {
    indexing::index(
        &place.root,
        listed,
        &mut place.index,
        now(),
        &place.languages,
    )
    .map_err(failed)
}

/// The code no language reads, in words: `2 Scala files, 1 Ruby files`.
fn unread_counted(unread: &[Unread]) -> String {
    let counted: Vec<String> = unread
        .iter()
        .map(|kind| {
            format!(
                "{} {} files",
                kind.files,
                defuse(&kind.kind, Shape::Line, PATH_SHOWN)
            )
        })
        .collect();
    counted.join(", ")
}

/// The code generated from a schema, in words: `12 files from Protobuf`.
fn generated_counted(generated: &[Generated]) -> String {
    let counted: Vec<String> = generated
        .iter()
        .map(|from| {
            format!(
                "{} files from {}",
                from.files,
                defuse(&from.from, Shape::Line, PATH_SHOWN)
            )
        })
        .collect();
    counted.join(", ")
}

/// The files each language claimed, in words: `12 Rust files, 3 Python
/// files`, a language that claimed none left out, and `0 files` where none
/// claimed any.
fn claimed<'a>(counts: impl IntoIterator<Item = (&'a str, usize)>) -> String {
    let named: Vec<String> = counts
        .into_iter()
        .filter(|&(_, count)| count > 0)
        .map(|(name, count)| format!("{count} {name} files"))
        .collect();
    if named.is_empty() {
        return "0 files".to_owned();
    }
    named.join(", ")
}

/// The newest commits read into the index where it does not keep them
/// already, and what that did in words.
fn read_history(place: &mut Place) -> Result<String, Failure> {
    let started = Instant::now();
    let Some(git) = &place.git else {
        return Ok(format!("  history: not read, {NO_REPOSITORY}\n"));
    };
    let history = history::read(
        git,
        &mut place.index,
        &place.root,
        history::MOST,
        &place.languages,
    )
    .map_err(failed)?;
    let left_out = history.total.saturating_sub(history.commits.len());
    Ok(format!(
        "  history: {} commits read, {} of them now{}, {} ms\n",
        history.commits.len(),
        history.read_now,
        match left_out {
            0 => String::new(),
            more => format!(", {more} older left out"),
        },
        started.elapsed().as_millis()
    ))
}

/// The turns recorded since the index last read them, and what that did in
/// words.
fn read_attention(place: &mut Place) -> Result<String, Failure> {
    let started = Instant::now();
    let brought = bring_attention(place)?;
    Ok(format!(
        "  attention: {} turns read from {} sessions{}, {} ms\n",
        brought.turns,
        brought.sources,
        match &brought.unread {
            Some(why) => format!(
                ", Niobe's store not read: {}",
                defuse(why, Shape::Line, PATH_SHOWN)
            ),
            None => String::new(),
        },
        started.elapsed().as_millis()
    ))
}

/// The turns of every session in the repository not read before, read into
/// the index with the places their calls worked on.
fn bring_attention(place: &mut Place) -> Result<attention::Brought, Failure> {
    let listed = indexing::ask(place.git.as_ref(), &place.root).map_err(failed)?;
    bring_attention_of(place, &listed.paths)
}

/// Every turn recorded since the index last read them, the places of
/// their calls read against the files git `listed`.
fn bring_attention_of(
    place: &mut Place,
    listed: &[RepoPath],
) -> Result<attention::Brought, Failure> {
    attention::bring_up_to_date(
        &place.root,
        listed,
        &mut place.index,
        &attention::Environment::of_this_process(),
    )
    .map_err(failed)
}

/// The compiler tier run after the syntax tier's index, `done` saying what
/// that did. Where the compiler's index cannot be kept the syntax tier's
/// stands, and whatever the compiler kept of each file before stands for
/// the files still as it read them.
fn run_precise(place: &mut Place, done: String) -> Result<String, Failure> {
    let started = Instant::now();
    let stopped = |done: &str, why: &str| Failure {
        done: done.to_owned(),
        why: format!(
            "{}; the syntax tier's index is kept and answers",
            defuse(why, Shape::Line, 2 * PATH_SHOWN)
        ),
    };
    let before = place
        .index
        .snapshot(&place.root)
        .map_err(|error| stopped(&done, &error.to_string()))?
        .ok_or_else(|| stopped(&done, "the repository is not indexed"))?;
    let indexers = indexers(&place.languages, &before);
    if indexers.is_empty() {
        return Err(stopped(
            &done,
            "no language of the files indexed has a compiler-grade indexer",
        ));
    }
    let taken = now();
    let work = precise::work_directory(&place.cache, &place.root);
    let around = indexing::surroundings(&place.root, &before.manifests);
    let indexed: Vec<RepoPath> = before.files.iter().map(|file| file.path.clone()).collect();
    let path = std::env::var_os("PATH");
    let ceiling = precise::Ceiling::new(precise::CEILING);
    let mut ran = Vec::new();
    let mut failed = Vec::new();
    let mut unrun = Vec::new();
    for (indexer, languages) in indexers {
        let sources: Vec<RepoPath> = before
            .files
            .iter()
            .filter(|file| {
                languages
                    .iter()
                    .any(|language| file.parser == language.parser())
            })
            .map(|file| file.path.clone())
            .collect();
        let program = Program::find(&indexer.program, path.as_deref()).ok_or_else(|| match indexer
            .program
            .starts_with('/')
        {
            true => format!("{} is no program that can be run", indexer.program),
            false => format!(
                "{} was not found on the absolute entries of PATH",
                indexer.program
            ),
        });
        let program = match program {
            Ok(program) => program,
            Err(why) => {
                failed.push(why);
                continue;
            }
        };
        let at = precise::Run {
            root: &place.root,
            work: &work,
            around: &around,
            sources: &sources,
            indexed: &indexed,
            path: path.as_deref(),
            ceiling: &ceiling,
        };
        match precise::run(&indexer, &program, at) {
            Ok(done) => ran.push((languages, indexer, done)),
            Err(precise::PreciseError::Ceiling { .. }) => unrun.push(indexer.name.to_string()),
            Err(why) => failed.push(why.to_string()),
        }
    }
    if !unrun.is_empty() {
        failed.push(ceiling.unrun(&unrun));
    }
    if ran.is_empty() {
        return Err(stopped(&done, &failed.join("; ")));
    }
    let listed = indexing::ask(place.git.as_ref(), &place.root)
        .map_err(|error| stopped(&done, &error.to_string()))?;
    indexing::index(
        &place.root,
        &listed,
        &mut place.index,
        now(),
        &place.languages,
    )
    .map_err(|error| stopped(&done, &error.to_string()))?;
    let after = place
        .index
        .snapshot(&place.root)
        .map_err(|error| stopped(&done, &error.to_string()))?
        .ok_or_else(|| stopped(&done, "the repository is not indexed"))?;
    let mut said = done;
    for (languages, indexer, done) in &ran {
        let scip = &done.scip;
        let kept = precise::kept(scip, &indexer.name, &before, &after, taken);
        place
            .index
            .save_precise(&place.root, &kept)
            .map_err(|error| stopped(&said, &error.to_string()))?;
        let skipped = scip.skipped();
        let generated = kept
            .files
            .iter()
            .filter(|file| {
                after
                    .generated_files
                    .binary_search_by(|one| one.path.cmp(&file.path))
                    .is_ok()
            })
            .count();
        said.push_str(&format!(
            "compiled by {}\n  {} of {} {} files kept{}, at {}\n  {} documents, {} symbols and {} ranges it wrote not read{}\n",
            defuse(&kept.tool, Shape::Line, PATH_SHOWN),
            kept.files.len().saturating_sub(generated),
            after
                .files
                .iter()
                .filter(|file| languages
                    .iter()
                    .any(|language| file.parser == language.parser()))
                .count(),
            named(languages),
            match generated {
                0 => String::new(),
                generated => format!(", and {generated} generated from a schema"),
            },
            precise::commit(kept.head.as_ref()),
            skipped.documents,
            skipped.symbols,
            skipped.ranges,
            match skipped.bounded {
                0 => String::new(),
                bounded => format!(
                    ", and {bounded} occurrences past the {} kept of one index left out",
                    niobe_logos_scip::MOST_OCCURRENCES
                ),
            },
        ));
        if let Some(built) = &done.built {
            said.push_str(&shown_built(built));
        }
    }
    if !failed.is_empty() {
        return Err(stopped(&said, &failed.join("; ")));
    }
    said.push_str(&format!("  {} ms\n", started.elapsed().as_millis()));
    Ok(said)
}

/// The compiler-grade indexers `--precise` runs, in the order of the set:
/// each that a language claiming a file indexed has, once for each name
/// however many languages share it, with those languages, as TypeScript and
/// JavaScript share one; Java and Kotlin run one program under two names,
/// each a run of its own. Each keeps an answer of its own, so a repository
/// of two languages with indexers of their own is read by both.
fn indexers<'a>(
    languages: &'a Languages,
    snapshot: &Snapshot,
) -> Vec<(Indexer, Vec<&'a dyn Language>)> {
    let mut found: Vec<(Indexer, Vec<&'a dyn Language>)> = Vec::new();
    for language in languages.iter() {
        let Some(indexer) = language.indexer() else {
            continue;
        };
        if !snapshot
            .files
            .iter()
            .any(|file| file.parser == language.parser())
        {
            continue;
        }
        match found.iter_mut().find(|(kept, _)| kept.name == indexer.name) {
            Some((_, sharing)) => sharing.push(language),
            None => found.push((indexer, vec![language])),
        }
    }
    found
}

/// What was built before an indexer ran, in words, on a line of its own.
fn shown_built(built: &precise::Built) -> String {
    let rounds = match built.rounds {
        1 => "1 round".to_owned(),
        more => format!("{more} rounds"),
    };
    match &built.failed {
        None if built.handed == 0 => String::new(),
        None => format!(
            "  {} built {} of the {} files it was handed for it, in {rounds}\n",
            built.program, built.compiled, built.handed
        ),
        Some(why) => format!(
            "  {} built nothing for it: {}\n",
            built.program,
            defuse(why, Shape::Line, 2 * PATH_SHOWN)
        ),
    }
}

/// The names of `languages`, in words: `TypeScript and JavaScript`.
fn named(languages: &[&dyn Language]) -> String {
    let names: Vec<&str> = languages.iter().map(|language| language.name()).collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

fn run_links(path: Option<&std::ffi::OsStr>) -> Result<String, Failure> {
    let level = match path {
        None => RepoPath::root(),
        Some(path) => {
            let written = path.to_str().ok_or_else(|| {
                failed(format!(
                    "`{}` is not a path the index holds",
                    defuse_bytes(path.as_encoded_bytes(), Shape::Line, PATH_SHOWN)
                ))
            })?;
            RepoPath::new(written.trim_end_matches('/')).map_err(|_| {
                failed(format!(
                    "`{}` is not a path inside the repository, from its root",
                    defuse(written, Shape::Line, PATH_SHOWN)
                ))
            })?
        }
    };
    let mut place = place()?;
    index_syntax(&mut place, Instant::now())?;
    let loaded = graph::load(&place.index, &place.root)
        .map_err(failed)?
        .ok_or_else(|| failed("the repository is not indexed"))?;
    let graph = loaded.graph(&place.languages).map_err(failed)?;
    let level = NodeId::Path(level);
    if graph.tree().get(&level).is_none() {
        return Err(failed(format!(
            "`{level}` is no folder or file the index holds"
        )));
    }
    let links = graph
        .tree()
        .links_at(&level, graph.uses())
        .map_err(failed)?;
    let names: Vec<String> = indexers(&place.languages, loaded.snapshot())
        .into_iter()
        .map(|(indexer, _)| indexer.name.into_owned())
        .collect();
    let indexers: Vec<&str> = names.iter().map(String::as_str).collect();
    Ok(shown_links(&loaded, &graph, &level, &links, &indexers))
}

/// The links under `level`, in words; `indexers` the programs `index
/// --precise` would run for the languages of the files indexed.
fn shown_links(
    loaded: &Loaded,
    graph: &Graph,
    level: &NodeId,
    links: &[Link],
    indexers: &[&str],
) -> String {
    let counts = graph.counts();
    let shown_level = match level {
        NodeId::Path(path) if path.is_root() => "the repository's root".to_owned(),
        other => defuse(&other.to_string(), Shape::Line, PATH_SHOWN),
    };
    let mut out = format!("links under {shown_level}: {}\n", links.len());
    for run in loaded.runs() {
        out.push_str(&format!(
            "  compiler  {}, {} files at {}: {} still as it read them\n",
            defuse(&run.tool, Shape::Line, PATH_SHOWN),
            run.files,
            precise::commit(run.head.as_ref()),
            run.still
        ));
    }
    let unrun: Vec<&str> = indexers
        .iter()
        .copied()
        .filter(|program| !loaded.runs().iter().any(|run| run.indexer == *program))
        .collect();
    if !unrun.is_empty() {
        out.push_str(&format!(
            "  compiler  {} never run: `logos index --precise` runs it, and until then its language's links are the syntax tier's alone\n",
            unrun.join(", ")
        ));
    } else if loaded.runs().is_empty() {
        out.push_str(
            "  compiler  none: no language of the files indexed has one Logos runs, so every link is best effort\n",
        );
    }
    out.push_str(&format!(
        "  syntax    {} files read from the text alone, their uses best effort\n",
        counts.best_effort
    ));
    for link in links {
        let name = |id: &NodeId| match graph.tree().get(id) {
            Some(node) if !node.name().is_empty() => node.name().to_owned(),
            Some(_) | None => id.to_string(),
        };
        let mut line = format!(
            "  {} -> {}  {} uses",
            defuse(&name(link.from()), Shape::Line, PATH_SHOWN),
            defuse(&name(link.to()), Shape::Line, PATH_SHOWN),
            link.uses()
        );
        if !link.is_exact() {
            line.push_str(&format!(", best effort ({} exact)", link.exact()));
        }
        if let Some(through) = link.through() {
            line.push_str(&format!(
                ", through {}",
                defuse(&through.to_string(), Shape::Line, PATH_SHOWN)
            ));
            if link.passed().len() > 1 {
                line.push_str(&format!(" ({})", passed(link)));
            }
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The parts a link's uses were written through, the most used first, with
/// how many uses each.
fn passed(link: &Link) -> String {
    let mut parts: Vec<(&NodeId, &u64)> = link.passed().iter().collect();
    parts.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let mut shown: Vec<String> = parts
        .iter()
        .take(PASSED_SHOWN)
        .map(|(part, uses)| {
            format!(
                "{} {uses}",
                defuse(&part.to_string(), Shape::Line, PATH_SHOWN)
            )
        })
        .collect();
    if parts.len() > PASSED_SHOWN {
        shown.push(format!("and {} more", parts.len() - PASSED_SHOWN));
    }
    shown.join(", ")
}

fn run_status() -> Result<String, Failure> {
    let mut place = place()?;
    index_syntax(&mut place, Instant::now())?;
    let snapshot = place.index.snapshot(&place.root).map_err(failed)?;
    let mut out = format!(
        "repository {}\nindex      {}\n",
        shown(&place.root),
        shown(place.index.path())
    );
    match snapshot {
        None => out.push_str("not indexed\n"),
        Some(snapshot) => out.push_str(&described(
            &snapshot,
            &place.languages,
            now(),
            place.git.is_some(),
        )),
    }
    Ok(out)
}

/// What a snapshot covers, in words; `in_git` where it is a repository's.
fn described(snapshot: &Snapshot, languages: &Languages, now: i64, in_git: bool) -> String {
    let mut out = String::new();
    let commit = match (&snapshot.head, in_git) {
        (Some(head), _) => head.to_string(),
        (None, true) => "none yet".to_owned(),
        (None, false) => format!("none: {NO_REPOSITORY}"),
    };
    out.push_str(&format!("commit     {commit}\n"));
    out.push_str(&format!(
        "indexed    {} of {} listed, {} ago\n",
        claimed(languages.iter().map(|language| {
            let count = snapshot
                .files
                .iter()
                .filter(|file| file.parser == language.parser())
                .count();
            (language.name(), count)
        })),
        snapshot.listed,
        ago(now.saturating_sub(snapshot.taken))
    ));
    let unread = match snapshot.unread.as_deref() {
        None => "not counted yet: `logos index` counts it".to_owned(),
        Some([]) => "none".to_owned(),
        Some(unread) => unread_counted(unread),
    };
    out.push_str(&format!("unread     {unread}\n"));
    let generated = match snapshot.generated.as_deref() {
        None => "not counted yet: `logos index` counts it".to_owned(),
        Some([]) => "none".to_owned(),
        Some(generated) => generated_counted(generated),
    };
    out.push_str(&format!("generated  {generated}\n"));
    let overlaid: Vec<&str> = snapshot
        .files
        .iter()
        .filter(|file| file.overlaid)
        .map(|file| file.path.as_str())
        .collect();
    out.push_str(&format!(
        "overlaid   {} lying over the commit\n",
        overlaid.len()
    ));
    for path in overlaid.iter().take(OVERLAID_SHOWN) {
        out.push_str(&format!("  {}\n", defuse(path, Shape::Line, PATH_SHOWN)));
    }
    if overlaid.len() > OVERLAID_SHOWN {
        out.push_str(&format!("  and {} more\n", overlaid.len() - OVERLAID_SHOWN));
    }
    out.push_str(&format!("not read   {}\n", snapshot.skipped.len()));
    for skipped in &snapshot.skipped {
        out.push_str(&format!(
            "  {}: {}\n",
            defuse(skipped.path.as_str(), Shape::Line, PATH_SHOWN),
            defuse(&skipped.why, Shape::Line, PATH_SHOWN)
        ));
    }
    out
}

/// A span of nanoseconds in the largest whole unit it holds.
fn ago(nanos: i64) -> String {
    let seconds = nanos.max(0) / 1_000_000_000;
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3_600 => format!("{} min", seconds / 60),
        3_600..86_400 => format!("{} h", seconds / 3_600),
        _ => format!("{} days", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::{Request, claimed, request};
    use std::ffi::OsString;

    fn asked(args: &[&str]) -> Request {
        request(args.iter().map(OsString::from))
    }

    #[test]
    fn the_files_claimed_name_only_the_languages_that_claimed_some() {
        assert_eq!(claimed([("Rust", 5), ("Python", 0)]), "5 Rust files");
        assert_eq!(
            claimed([("Rust", 5), ("Python", 2)]),
            "5 Rust files, 2 Python files"
        );
        assert_eq!(claimed([("Rust", 0), ("Python", 0)]), "0 files");
    }

    #[test]
    fn the_first_argument_decides_what_is_asked() {
        assert_eq!(asked(&[]), Request::Nothing);
        assert_eq!(asked(&["--version"]), Request::Version);
        assert_eq!(asked(&["-V"]), Request::Version);
        assert_eq!(asked(&["--help"]), Request::Help);
        assert_eq!(asked(&["index", "--help"]), Request::Help);
        assert_eq!(asked(&["index", "-h"]), Request::Help);
        assert_eq!(asked(&["-h"]), Request::Help);
        assert_eq!(asked(&["index"]), Request::Index { precise: false });
        assert_eq!(
            asked(&["index", "--precise"]),
            Request::Index { precise: true }
        );
        assert_eq!(
            asked(&["index", "--fast"]),
            Request::Unknown(OsString::from("--fast"))
        );
        assert_eq!(asked(&["status"]), Request::Status);
        assert_eq!(asked(&["links"]), Request::Links(None));
        assert_eq!(
            asked(&["links", "src"]),
            Request::Links(Some(OsString::from("src")))
        );
        assert_eq!(
            asked(&["links", "src", "more"]),
            Request::Unknown(OsString::from("more"))
        );
        assert_eq!(asked(&["attention"]), Request::Attention(None));
        assert_eq!(asked(&["proofs"]), Request::Proofs(None));
        assert_eq!(
            asked(&["node"]),
            Request::Node {
                part: None,
                json: false
            }
        );
        assert_eq!(
            asked(&["node", "--json", "src/a.rs:3"]),
            Request::Node {
                part: Some("src/a.rs:3".into()),
                json: true
            }
        );
        assert_eq!(
            asked(&["node", "src/a.rs", "--json"]),
            Request::Node {
                part: Some("src/a.rs".into()),
                json: true
            }
        );
        assert_eq!(asked(&["node", "a", "b"]), Request::Unknown("b".into()));
        assert_eq!(
            asked(&["graph"]),
            Request::Graph {
                part: None,
                json: false
            }
        );
        assert_eq!(
            asked(&["graph", "--json", "src"]),
            Request::Graph {
                part: Some("src".into()),
                json: true
            }
        );
        assert_eq!(asked(&["graph", "a", "b"]), Request::Unknown("b".into()));
        assert_eq!(
            asked(&["node", "--json", "--json"]),
            Request::Unknown("--json".into())
        );
        assert_eq!(
            asked(&["proofs", "src/a.rs"]),
            Request::Proofs(Some(OsString::from("src/a.rs")))
        );
        assert_eq!(
            asked(&["attention", "src"]),
            Request::Attention(Some(OsString::from("src")))
        );
        assert_eq!(
            asked(&["attention", "src", "more"]),
            Request::Unknown(OsString::from("more"))
        );
        assert_eq!(asked(&["init"]), Request::Init { user: false });
        assert_eq!(asked(&["init", "--user"]), Request::Init { user: true });
        assert_eq!(asked(&["mcp"]), Request::Mcp);
        assert_eq!(asked(&["serve"]), Request::Serve);
        assert_eq!(
            asked(&["mcp", "--stdio"]),
            Request::Unknown(OsString::from("--stdio"))
        );
        assert_eq!(
            asked(&["init", "now"]),
            Request::Unknown(OsString::from("now"))
        );
        assert_eq!(asked(&["decisions"]), Request::Decisions(None));
        assert_eq!(asked(&["history"]), Request::History(None));
        assert_eq!(
            asked(&["history", "src"]),
            Request::History(Some(OsString::from("src")))
        );
        assert_eq!(
            asked(&["decisions", "src"]),
            Request::Decisions(Some(OsString::from("src")))
        );
        assert_eq!(
            asked(&["decide"]),
            Request::Needs("decide needs what was decided")
        );
        assert!(matches!(
            asked(&["decide", "Refuse it."]),
            Request::Decide(_)
        ));
        assert_eq!(
            asked(&["decide", "Refuse it.", "--fast"]),
            Request::Unknown(OsString::from("--fast"))
        );
        assert_eq!(
            asked(&["indexes"]),
            Request::Unknown(OsString::from("indexes"))
        );
    }

    #[test]
    fn a_reading_command_takes_what_it_reads_and_json_in_either_order() {
        assert_eq!(
            asked(&["card", "src/a.rs:3"]),
            Request::Card {
                part: "src/a.rs:3".into(),
                json: false
            }
        );
        assert_eq!(
            asked(&["find", "--json", "load"]),
            Request::Find {
                text: "load".into(),
                json: true
            }
        );
        assert_eq!(
            asked(&["refs", "Index", "--json"]),
            Request::Refs {
                part: "Index".into(),
                json: true
            }
        );
        assert_eq!(asked(&["refs", "a", "b"]), Request::Unknown("b".into()));
    }

    #[test]
    fn a_reading_command_without_what_it_reads_says_so() {
        assert_eq!(
            asked(&["card"]),
            Request::Needs("card needs the part it is of")
        );
        assert_eq!(
            asked(&["find", "--json"]),
            Request::Needs("find needs the text a name holds")
        );
        assert_eq!(
            asked(&["refs"]),
            Request::Needs("refs needs the part whose uses it lists")
        );
    }
}
