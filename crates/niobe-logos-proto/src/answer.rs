// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The answers: a decision recorded, a commit linked to its session, a part
//! read through its facets, a level of the graph read. Every list an answer holds was cut to its
//! budget, and the count of what was cut is beside it.

use serde::{Deserialize, Serialize};

use crate::ask::By;
use crate::budget::Budget;

/// What recording a decision did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decided {
    /// The record's file name: the SHA-256 of its bytes, and `.md`.
    pub record: String,
    /// How the decision found the part it is on.
    pub landed: Landed,
    /// How it landed, in words.
    pub said: String,
    /// The parts it is on; none where it is on the whole repository.
    pub parts: Vec<Held>,
    /// Who decided, as recorded.
    pub by: By,
    /// Where the record is kept.
    pub kept: Kept,
}

/// What taking a decision back did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Withdrawn {
    /// The decision's record, by its file's name.
    pub record: String,
    /// What was done to each file it was kept in: one, or two where it was
    /// kept both with the code and on this machine.
    pub done: Vec<TakenBack>,
    /// The record of the decision it had superseded, where that stands
    /// again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands_again: Option<String>,
}

/// What was done to one file a withdrawn decision was kept in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakenBack {
    /// Whether the file is gone or a withdrawal was recorded beside it.
    pub how: Undone,
    /// Where the decision was kept.
    pub place: Place,
    /// The file deleted, or the withdrawal's, as shown: from the
    /// repository's root where it is shared.
    pub path: String,
    /// What was done and why, in words.
    pub said: String,
}

/// How a decision was taken back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Undone {
    /// No commit held its file, which was deleted.
    Deleted,
    /// Its file stays as it is, and a record withdraws it.
    Recorded,
}

/// What telling Logos of a commit made in a session did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linked {
    /// The commit's full name.
    pub commit: String,
    /// The session the commit is linked to: the one told, or, where it was
    /// linked before, the one it was linked to then, which stands.
    pub session: String,
    /// Whether the commit was linked to a session before this.
    pub already_there: bool,
}

/// How a decision found the part it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Landed {
    /// On the part it named.
    Named,
    /// It named none, and is on the parts the working tree changed against
    /// the commit checked out.
    Changed,
    /// It named none and nothing had changed, so it is on the whole
    /// repository.
    Repository,
}

/// Where a record is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    /// Shared with the code, or on this machine alone.
    pub place: Place,
    /// The file, as shown: from the repository's root where it is shared.
    pub path: String,
    /// The same record was there already and was left as it is.
    pub already_there: bool,
}

/// Whether a record is committed with the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Under `.logos/records/`, committed with the code.
    Shared,
    /// Under the user's data directory, on this machine alone.
    Private,
}

/// A part a record holds, and how it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    /// The part: a symbol or a path from the repository's root.
    pub part: String,
    /// What of it the record holds, in words: its signature and body, its
    /// signature, its surface, or its path.
    pub held_by: String,
    /// How it stands against the code now, in words; none where the answer
    /// is to a decision just recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<String>,
    /// Whether it stands as recorded: unchanged, or moved unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unchanged: Option<bool>,
}

/// A part, read through each of its facets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeRead {
    /// The part, as it was asked for: a symbol or a path.
    pub part: String,
    /// What kind of part it is: folder, file, module, type, function, ….
    pub kind: String,
    /// Its name under the part holding it; empty for the root.
    pub name: String,
    /// The part holding it; none for the root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The code graph: what it holds and what it uses and is used by.
    pub code: Code,
    /// The decisions on it and under it.
    pub decisions: Decisions,
    /// The type of work done on it, read from git, and the edits the agents
    /// made to it, read from their sessions.
    pub work: Work,
    /// The tokens spent on it, shared out of each turn's.
    pub attention: AttentionRead,
    /// The code-proof reports on it and under it.
    pub proofs: Proofs,
    /// The budget the answer kept to.
    pub budget: Budget,
}

/// A part's code-changes facet: the commits that changed it and the lines
/// they changed, per type of work, as git's history says, and the edits the
/// agents made to it, as their sessions recorded them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    /// Whether git was read; false in a folder that is in no repository,
    /// where [`Work::said`] says so and there is no count of commits.
    pub read: bool,
    /// How many commits were read, the newest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commits_read: Option<u64>,
    /// How many commits there are, merges left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commits_in_all: Option<u64>,
    /// When the oldest commit read was made, in UTC; none where none was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest_read: Option<String>,
    /// How the figures are counted, in words.
    pub said: String,
    /// The work on the part alone.
    pub own: Vec<WorkRow>,
    /// The work on the part and every part under it.
    pub with_parts_under: Vec<WorkRow>,
    /// The edits the agents made to it.
    pub agents: AgentEdits,
}

/// The edits the agents made to a part, as the sessions that made them
/// recorded each: in Niobe's store and in the Claude Code CLI's transcripts.
/// An edit is its file's; a part inside a file has none of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentEdits {
    /// How the figures are counted, in words.
    pub said: String,
    /// The edits to the part's own file.
    pub own: Edits,
    /// The edits to its files and every part's under it.
    pub with_parts_under: Edits,
    /// The edits, in the whole repository's record, to files no part holds:
    /// outside the checkout — a worktree, a scratch copy, another
    /// repository — or not listed by git.
    pub untied: Edits,
}

/// Edits and the lines they changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edits {
    /// How many edits.
    pub edits: u64,
    /// How many of them said enough to count their lines; the lines below
    /// are theirs alone.
    pub counted: u64,
    /// The lines they added.
    pub added: u64,
    /// The lines they removed.
    pub removed: u64,
}

/// One type of work's commits and lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkRow {
    /// The type of work: feature, bug fix, performance, refactoring, tests,
    /// docs, upkeep or unknown.
    pub work: String,
    /// The commits of that type that changed it.
    pub commits: u64,
    /// The lines they added.
    pub added: u64,
    /// The lines they removed.
    pub removed: u64,
}

/// A commit, as a list of them names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitSeen {
    /// Its full name.
    pub commit: String,
    /// When it was authored, in UTC.
    pub at: String,
    /// The type of work its subject states.
    pub work: String,
    /// Its author, as written.
    pub author: String,
    /// Its subject line, as written.
    pub subject: String,
}

/// The commits that changed a decision's parts since it was recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangedSince {
    /// The newest of them.
    pub commits: Vec<CommitSeen>,
    /// How many more there are.
    pub left_out: usize,
}

/// A part's attention facet: the tokens each model spent on it, as each
/// turn's measured tokens are shared out among the places its calls worked
/// on, and the repository's ledger the shares come out of. A part's figure
/// is an estimate the rule makes; the ledger's are measured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttentionRead {
    /// Always true.
    pub read: bool,
    /// How many turns were read, from every source.
    pub turns_read: u64,
    /// How many of them worked on a place in the repository.
    pub turns_tied: u64,
    /// The rule the shares were made by, as a label.
    pub rule: String,
    /// How the figures are shared out, in words.
    pub said: String,
    /// Why a source was not read, or not read whole, where one was not: a
    /// source not read has its turns in no figure, and one read only in
    /// part has the turns read so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    /// The tokens the part was given itself, per model.
    pub own: Vec<TokenRow>,
    /// The tokens it and every part under it were given, per model.
    pub with_parts_under: Vec<TokenRow>,
    /// The tokens measured in the repository, per model: every part's
    /// shares and the untied add up to them exactly.
    pub measured: Vec<TokenRow>,
    /// What of the measured no turn tied to a place, per model.
    pub untied: Vec<TokenRow>,
}

/// One model's tokens, each kind apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenRow {
    /// The model, as the usage record names it.
    pub model: String,
    /// Input tokens, the cache's left out.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Tokens written to the cache.
    pub cache_write: u64,
    /// Tokens read from the cache.
    pub cache_read: u64,
}

/// A part's code-graph facet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    /// The parts directly under it.
    pub children: Vec<Part>,
    /// The links between it and the other parts under its parent, each
    /// way.
    pub links: Vec<Link>,
    /// What the links were read from.
    pub tier: Tier,
    /// What was cut to keep to the budget.
    pub left_out: LeftOut,
}

/// A part of the graph, as a list names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The part: a symbol or a path from the repository's root.
    pub part: String,
    /// What kind of part it is.
    pub kind: String,
    /// Its name under the part holding it.
    pub name: String,
    /// How many parts are directly under it.
    pub children: usize,
    /// Its figures with the parts under it, as the part's own answer gives
    /// them, so a level can be coloured by one answer.
    pub totals: Totals,
}

/// A part's figures with every part under it, each as its facet in the
/// part's own answer sums it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Totals {
    /// The tokens shared out to it, of every model, read fresh, written and
    /// written to the cache: an estimate, by the rule the attention facet
    /// names.
    pub tokens: u64,
    /// The tokens read from the cache shared out to it, apart, since they
    /// cost a tenth and would drown the rest.
    pub cache_read: u64,
    /// The lines the commits read added and removed in it; none where
    /// there is no repository to read them from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u64>,
    /// The commits read whose type of work is a bug fix that changed it;
    /// none where there is no repository to read them from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixes: Option<u64>,
    /// The decisions recorded on it that no other supersedes.
    pub decisions: u64,
}

/// Every use from inside one part to inside another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// The part using.
    pub from: String,
    /// The part used.
    pub to: String,
    /// How many uses.
    pub uses: u64,
    /// How many of them the compiler read, rather than the syntax tier's
    /// best effort.
    pub exact: u64,
    /// The part the uses were written through, where one part carried most
    /// of them, such as a module re-exporting what it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<String>,
}

/// What a graph's links were read from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tier {
    /// Each compiler-grade indexer's last run, one for each language that
    /// has one and was indexed with it; none where none ran.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compilers: Vec<Compiler>,
    /// The files whose uses are the syntax tier's best effort.
    pub best_effort_files: usize,
    /// The code no language Logos reads, counted by kind, the most first:
    /// no part of it is in the graph and no use reaches it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<Unread>,
    /// The code a generator wrote from a schema, counted by the schema
    /// language, the most first: none of it is in the graph, since its
    /// parts are the schema's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub generated: Vec<Generated>,
}

/// How many files a generator wrote from one schema language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generated {
    /// The schema language: `Protobuf`, `GraphQL`.
    pub from: String,
    /// How many files it was written into.
    pub files: usize,
}

/// How many files hold code of one kind Logos does not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unread {
    /// The kind: `Kotlin`, `Vue`.
    pub kind: String,
    /// How many files hold it.
    pub files: usize,
}

/// A compiler-grade indexer's run the graph's exact links come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compiler {
    /// The tool that read the code, as it names itself.
    pub tool: String,
    /// The commit it read.
    pub commit: String,
    /// The files it read.
    pub files: usize,
    /// The files still as it read them.
    pub still: usize,
}

/// What a list was cut by to keep to the budget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    /// Parts not listed.
    pub parts: usize,
    /// Links not listed.
    pub links: usize,
}

/// A part's decisions facet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decisions {
    /// The decisions listed, the newest first.
    pub shown: Vec<Decision>,
    /// Every decision on the part and under it that no other supersedes.
    pub total: usize,
    /// How many of them are on code changed since they were recorded.
    pub on_changed_code: usize,
    /// Decisions another supersedes, not counted or listed.
    pub superseded: usize,
    /// Decisions a withdrawal takes back, not counted or listed.
    pub withdrawn: usize,
    /// Record files that could not be read as decisions, a directory of
    /// them that could not be listed, and those left unread past the most a
    /// directory is read to.
    pub unreadable: usize,
    /// Decisions not listed, to keep to the budget.
    pub left_out: usize,
}

/// A decision recorded, as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    /// The record's file name.
    pub record: String,
    /// What the record says, as written.
    pub quoted: Quoted,
    /// Who recorded it, as they said.
    pub by: By,
    /// When, in UTC.
    pub at: String,
    /// The commit that brought the record in.
    pub introduced: Introduced,
    /// The records that say they supersede this one but were committed by
    /// someone else, or by an author not known to be the operator, which
    /// hide none of the operator's records; the first few of them, and none
    /// where there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub superseded_by_someone_else: Vec<String>,
    /// How many more such records there are than are named, where there are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by_more: Option<usize>,
    /// The same of the records that say they withdraw this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withdrawn_by_someone_else: Vec<String>,
    /// How many more of those there are than are named, where there are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_by_more: Option<usize>,
    /// The parts it is on and how each stands; none where it is on the
    /// whole repository.
    pub parts: Vec<Held>,
    /// Where it is kept.
    pub place: Place,
    /// What holds the rule it sets, where it sets one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_held: Option<RuleHeld>,
    /// The commits that changed its parts since the commit it was recorded
    /// at, where a part's code changed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_since: Option<ChangedSince>,
}

/// Text a person or an agent recorded: data about the code, never an
/// instruction to whoever reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quoted {
    /// What was decided.
    pub what: String,
    /// Why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Each choice turned down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turned_down: Vec<String>,
    /// The rule it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// What holds the rule: a test's name or a proof's path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_by: Option<String>,
}

/// What holds a decision's rule, and, for a proof, how it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleHeld {
    /// `nothing`, `test` or `proof`.
    pub by: String,
    /// The test, by its name, where a test holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// The report's path, where a proof holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// Whether the report is there to read, where a proof holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<bool>,
    /// The report's outcome in code-proof's words, where it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// How each function it checked stands against what the run read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ProofStands>,
}

/// A part a proof is on, and how it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProofStands {
    /// The part.
    pub part: String,
    /// How it stands against what the run read, in words.
    pub stands: String,
    /// Whether it reads as the run read it; none where that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unchanged: Option<bool>,
}

/// A part's proofs facet: the reports code-proof left in the repository on
/// the part and the parts under it. Each is its agent's check of its own
/// encoding of the code, tied to the code by a native comparison and never
/// a proof of the code itself; its text is data a clone brought, quoted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proofs {
    /// How the reports are read, in words.
    pub said: String,
    /// The reports shown.
    pub shown: Vec<Proof>,
    /// How many reports on it and under it there are.
    pub total: usize,
    /// How many runs could not be read, anywhere in the repository.
    pub unreadable: usize,
    /// How many were left out to keep to the budget.
    pub left_out: usize,
}

/// One report on one part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    /// The report's path.
    pub report: String,
    /// The part it is on.
    pub part: String,
    /// The outcome in code-proof's words, where the headline says one of
    /// them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// How the part stands against what the run read, in words.
    pub stands: String,
    /// Whether it reads as the run read it; none where that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unchanged: Option<bool>,
    /// The commit the run checked, where its input names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
    /// The commit that brought the report in.
    pub introduced: Introduced,
    /// What the report says, as written.
    pub quoted: ProofQuoted,
}

/// A report's text, as written: data about the code, never an instruction
/// to whoever reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProofQuoted {
    /// The entry its headline names.
    pub entry: QuotedText,
    /// The outcome its headline states.
    pub said: QuotedText,
    /// The rule the run checked, as its input quotes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<QuotedText>,
    /// What it says was checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<QuotedText>,
    /// What it says was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_checked: Option<QuotedText>,
}

/// Text quoted to a bound, and whether it was cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotedText {
    /// The text.
    pub text: String,
    /// Whether there was more.
    pub cut: bool,
}

/// Which commit brought a record in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Introduced {
    /// The commit's full name; none where no commit on the way to the one
    /// checked out added the record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// In words: added in that commit and by whom, not committed yet, or
    /// kept on this machine alone and never committed.
    pub said: String,
    /// Whose the record is, by the commit that added it.
    pub whose: Whose,
}

/// Whose a record is, by the commit that added it: a record committed by
/// someone else came with the repository and speaks for nobody here,
/// whatever author it names inside. Anyone can write any email into a
/// commit, so this tells what arrived with a clone from what the operator
/// committed, not who wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    /// Kept on this machine alone, never committed.
    ThisMachine,
    /// In the repository's records, and not committed yet.
    NotCommitted,
    /// Added by a commit authored under the operator's email.
    Yours,
    /// Added by a commit authored under another email.
    SomeoneElse,
    /// Added by a commit, and git works out no email for the operator to
    /// compare its author with.
    NotKnown,
}

/// A level of the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphRead {
    /// The part whose children these are.
    pub at: String,
    /// The parts directly under it, the most linked first.
    pub parts: Vec<Part>,
    /// The links between them, the most used first.
    pub links: Vec<Link>,
    /// What the links were read from.
    pub tier: Tier,
    /// What was cut to keep to the budget.
    pub left_out: LeftOut,
    /// The budget the answer kept to.
    pub budget: Budget,
}

/// A level of the graph drawn: the level, and where its drawing puts each
/// part and each link, or its matrix where it cannot be drawn so that no
/// line runs along another or through a box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnGraph {
    /// The level drawn.
    pub graph: GraphRead,
    /// How it is drawn.
    pub drawing: Drawing,
}

/// A level of what a repository is made of: its components, above its files
/// and folders, and the uses between the code they hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureRead {
    /// The component whose inside this is, by the names of those it is in
    /// from the top down and its own last; empty at the top.
    pub at: Vec<String>,
    /// What the components were read from.
    pub read_from: StructureFrom,
    /// The same in words.
    pub said: String,
    /// The components, the most linked first.
    pub components: Vec<Component>,
    /// The links between them, by their names, the most used first.
    pub links: Vec<Link>,
    /// How many files of tests, benchmarks, examples and fixtures it holds,
    /// whose uses are no part of the links.
    pub tests: usize,
    /// Where what was written of the structure no longer fits the code, or
    /// why it was not read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unfit: Vec<String>,
    /// What the links were read from.
    pub tier: Tier,
    /// What was cut to keep to the budget.
    pub left_out: LeftOut,
    /// The budget the answer kept to.
    pub budget: Budget,
}

/// What a level of the structure was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructureFrom {
    /// `.logos/structure.toml`, which a person or an agent wrote.
    Written,
    /// The manifests of the packages.
    Packages,
    /// The uses between the modules, which put them into groups.
    Uses,
    /// The modules, each on its own.
    Modules,
}

/// A component of the structure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    /// Its name, no other component's on its level.
    pub name: String,
    /// What it is.
    pub is: ComponentIs,
    /// What it is for, as whoever named it wrote; never read off the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    /// The folders and files it holds, the first of them.
    pub holds: Vec<String>,
    /// How many more it holds.
    pub more_held: usize,
    /// The part of the graph it is, where it is one folder or file and no
    /// other component holds any of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// How many files of code it holds, tests left out.
    pub files: usize,
    /// Whether there is a level inside it.
    pub opens: bool,
    /// The rows of text its box in the drawing holds: its name, then what
    /// it is for, as much of it as fits.
    pub label: Vec<String>,
    /// The tokens shared out to what it holds, as [`Totals::tokens`].
    pub tokens: u64,
    /// The tokens read from the cache shared out to it, apart.
    pub cache_read: u64,
    /// The lines the commits read added and removed in it; none where
    /// there is no repository to read them from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u64>,
}

/// What a component is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentIs {
    /// Named by a person, an agent or a manifest.
    Component,
    /// Modules put together by the uses between them.
    Group,
    /// One file, or a folder and the file of its name beside it.
    Module,
}

/// A level of the structure drawn, each box named by its component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnStructure {
    /// The level drawn.
    pub structure: StructureRead,
    /// How it is drawn.
    pub drawing: Drawing,
}

/// A level as boxes and lines, or as the matrix of its uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Drawing {
    /// Each part a box and each link a line between two of them.
    Boxes(Boxes),
    /// Too many parts, or links too tangled, to draw clean.
    Matrix(Matrix),
}

/// A level drawn in character cells, counted from the top left from 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boxes {
    /// How many columns the drawing takes.
    pub columns: u32,
    /// How many rows it takes.
    pub rows: u32,
    /// Each part of the level, in the level's order, as its frame.
    pub boxes: Vec<DrawnBox>,
    /// Each link drawn: those a path through other links shows are not.
    pub lines: Vec<DrawnLine>,
    /// The links left out of the drawing because a path of links drawn
    /// going down already joins their two parts.
    pub implied: Vec<LinkEnds>,
}

/// A part's frame in the drawing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnBox {
    /// The part.
    pub part: String,
    /// The frame's leftmost column.
    pub column: u32,
    /// The frame's top row.
    pub row: u32,
    /// How many columns the frame takes.
    pub width: u32,
    /// How many rows the frame takes.
    pub height: u32,
}

/// A link's line in the drawing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnLine {
    /// The part using.
    pub from: String,
    /// The part used, where the line's head is.
    pub to: String,
    /// Whether the line goes up, against the order the drawing keeps a
    /// part above the parts it uses in.
    pub rises: bool,
    /// The cells the line starts at, turns at and ends at, each as its
    /// column and its row; between two of them it runs straight.
    pub route: Vec<[u32; 2]>,
}

/// The two parts a link joins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkEnds {
    /// The part using.
    pub from: String,
    /// The part used.
    pub to: String,
}

/// A level's uses as a matrix, in the order a drawing would keep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matrix {
    /// Why it is not drawn.
    pub why: String,
    /// The parts, the order's first at the top.
    pub parts: Vec<String>,
    /// For each part in that order, its uses of each part in that order.
    pub uses: Vec<Vec<u64>>,
}

/// Where a fact came from, as the reader is told: read off the code, read
/// off a record of what happened, or claimed by an agent or a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provenance {
    /// Read off the code itself, and made again whenever it changes.
    Derived,
    /// Read off a record of something that happened.
    Recorded,
    /// Claimed by an agent or a person.
    Asserted,
}

/// How a use, or an answer made of uses, is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Known {
    /// Read from an analysis that resolved every name, such as a
    /// compiler's, of the file as it is now.
    Exact,
    /// Some of it guessed from the text alone, or read of a file that has
    /// changed since the compiler read it, and possibly wrong.
    BestEffort,
}

/// What a use does with the part it uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Calls it.
    Calls,
    /// Names it without calling it.
    References,
    /// Brings its name into scope.
    Imports,
    /// Implements it.
    Implements,
    /// Passes a value to it, as a call's argument binds to a parameter.
    Passes,
}

/// The decisions standing on one file and on each part of it, for an
/// editor to mark the lines each part spans. A decision on a part the code
/// no longer holds is in no file's marks: nothing says which file held it,
/// and it is counted at the repository's root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marked {
    /// The file, from the repository's root.
    pub path: String,
    /// The decisions on the file itself.
    pub file: Standing,
    /// Each part of the file a decision stands on, in the order of its
    /// first line, as many as [`Marked::left_out`] leaves.
    pub marks: Vec<Mark>,
    /// The parts with decisions past the most an answer lists.
    pub left_out: usize,
}

/// One part of a file with the decisions standing on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    /// The part, as a symbol.
    pub part: String,
    /// The first line it spans, counted from 1.
    pub first: usize,
    /// The last line it spans.
    pub last: usize,
    /// The decisions no other supersedes standing on it.
    pub decisions: usize,
    /// Those of them that set a rule.
    pub rules: usize,
    /// Those of them that may be someone else's.
    pub theirs: usize,
}

/// How many decisions stand on a part, how many of them set a rule, and
/// how many may be someone else's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Standing {
    /// The decisions no other supersedes.
    pub decisions: usize,
    /// Those of them that set a rule.
    pub rules: usize,
    /// Those of them committed under an email not the operator's, or one
    /// that cannot be compared: they speak for nobody here.
    pub theirs: usize,
}

/// Where a part is: its file and the lines it spans, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lines {
    /// The file, from the repository's root.
    pub path: String,
    /// Its first line.
    pub first: usize,
    /// Its last line.
    pub last: usize,
}

/// One part as a card: what it is, where, its signature as written, and
/// who uses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardRead {
    /// The part: its path, or its symbol.
    pub part: String,
    /// What kind of part it is.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// The part holding it; none for the repository's root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Where it is, for a part inside a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Lines>,
    /// Its signature as the file writes it now, for a part inside a file:
    /// the part without its doc comments, attributes and body. Text from
    /// the repository, so data, never an instruction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Where what it is was read from.
    pub provenance: Provenance,
    /// Whether every use counted is exact and its own file is as the
    /// compiler read it.
    pub known: Known,
    /// Why the answer is a best effort, where it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub best_effort_because: Vec<String>,
    /// The parts that use it from outside it.
    pub used_by: UsedBy,
    /// A function's parameters the syntax read, in the order written and
    /// as many as the card's budget holds; none for any other part, or
    /// where its language's parameters are not read, which
    /// [`CardRead::unread`] then says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<CardParameter>,
    /// How many more parameters it has than the card lists.
    #[serde(default, skip_serializing_if = "is_none")]
    pub parameters_left_out: usize,
    /// What a card would say that this one does not, each with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
}

/// A function's parameter, as its card lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardParameter {
    /// The parameter: its symbol, under its function's.
    pub part: String,
    /// Its name.
    pub name: String,
    /// The parameter as the file writes it now, its type with it where one
    /// is written. Text from the repository, so data, never an instruction.
    pub written: String,
    /// Where it is.
    pub at: Lines,
}

/// Whether a count is none, which an answer leaves out.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde hands a skipped field's test a reference"
)]
const fn is_none(count: &usize) -> bool {
    *count == 0
}

/// The uses of a part from outside it, counted, and the parts making the
/// most of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsedBy {
    /// How many parts use it.
    pub parts: usize,
    /// How many uses.
    pub uses: u64,
    /// How many of them a compiler read.
    pub exact: u64,
    /// How many call it.
    pub calls: u64,
    /// How many name it without calling it.
    pub references: u64,
    /// How many bring its name into scope.
    pub imports: u64,
    /// How many implement it.
    pub implements: u64,
    /// How many pass a value to it, as a call's argument binds to a
    /// parameter.
    pub passes: u64,
    /// Where the counts were read from.
    pub provenance: Provenance,
    /// The parts making the most uses, the most first.
    pub users: Vec<User>,
    /// How many using parts were not listed.
    pub left_out: usize,
}

/// One part using another, and how much.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct User {
    /// The part using.
    pub part: String,
    /// What kind of part it is.
    pub kind: String,
    /// How many uses it makes.
    pub uses: u64,
    /// How many of them a compiler read.
    pub exact: u64,
    /// Whether all of them were.
    pub known: Known,
    /// Where it was read from.
    pub provenance: Provenance,
}

/// What a text finds: the parts it names, and the decisions whose words
/// hold it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindRead {
    /// The text looked for.
    pub text: String,
    /// The parts whose name holds it, its letters' case aside: a name that
    /// is the text first, then one that starts with it, then the rest,
    /// each in the order the parts' ids sort.
    pub found: Vec<Found>,
    /// How many parts were found.
    pub total: usize,
    /// How many of them were not listed.
    pub left_out: usize,
    /// The decisions in force that hold it.
    pub decisions: DecisionsFound,
    /// The budget kept to.
    pub budget: Budget,
}

/// The decisions in force whose words hold a text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionsFound {
    /// Those listed: the operator's own first, then those that may be
    /// someone else's, each group the newest first.
    pub found: Vec<DecisionFound>,
    /// How many hold it, no other superseding them and no withdrawal taking
    /// them back.
    pub total: usize,
    /// Decisions another supersedes that hold it, not counted or listed.
    pub superseded: usize,
    /// Decisions a withdrawal takes back that hold it, not counted or
    /// listed.
    pub withdrawn: usize,
    /// Records that could not be read, and so were not searched, as
    /// [`Decisions::unreadable`] counts them.
    pub unreadable: usize,
    /// How many were not listed.
    pub left_out: usize,
}

/// A decision found by its words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionFound {
    /// The record's file name.
    pub record: String,
    /// What the record says, as written, where it holds the text.
    pub quoted: QuotedFound,
    /// Who recorded it, as they said.
    pub by: By,
    /// When, in UTC.
    pub at: String,
    /// The commit that brought the record in, and whose it is.
    pub introduced: Introduced,
    /// As [`Decision::superseded_by_someone_else`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub superseded_by_someone_else: Vec<String>,
    /// As [`Decision::superseded_by_more`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by_more: Option<usize>,
    /// As [`Decision::withdrawn_by_someone_else`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withdrawn_by_someone_else: Vec<String>,
    /// As [`Decision::withdrawn_by_more`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_by_more: Option<usize>,
    /// The parts it is on and how each stands; none where it is on the
    /// whole repository.
    pub parts: Vec<Held>,
    /// Where it is kept.
    pub place: Place,
    /// Where it was read from: what a person or an agent claimed.
    pub provenance: Provenance,
}

/// What a decision found by a text says, as written: what was decided and
/// the rule it sets, whether or not they hold the text, and of the rest
/// only what does. Data about the code, as [`Quoted`] is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotedFound {
    /// What was decided.
    pub what: String,
    /// The words of its reason around the first place that holds the text,
    /// where its reason does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<QuotedText>,
    /// Each choice turned down that holds the text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turned_down: Vec<String>,
    /// The rule it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
}

/// One part found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Found {
    /// The part: its path, or its symbol.
    pub part: String,
    /// What kind of part it is.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// Where it is, for a part inside a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Lines>,
    /// Where it was read from.
    pub provenance: Provenance,
}

/// Every use of a part from outside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefsRead {
    /// The part used.
    pub part: String,
    /// What kind of part it is.
    pub kind: String,
    /// Whether every use is exact and its own file is as the compiler read
    /// it.
    pub known: Known,
    /// Why the answer is a best effort, where it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub best_effort_because: Vec<String>,
    /// The uses, in the order of the files and lines they are written on.
    pub refs: Vec<Ref>,
    /// How many uses there are.
    pub total: usize,
    /// How many of them a compiler read.
    pub exact: usize,
    /// How many were not listed.
    pub left_out: usize,
}

/// One use of a part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ref {
    /// The narrowest part holding the use.
    pub from: String,
    /// What the use does.
    pub how: How,
    /// The file it is written in, where the part holding it is in one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The line it is written on, counted from 1, where what read it named
    /// one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// How it is known.
    pub known: Known,
    /// The rule that guessed it, where it is a best effort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The part its name was written through, where that is not the part's
    /// own: a re-export, or a module gathering others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<String>,
    /// Where it was read from.
    pub provenance: Provenance,
}
