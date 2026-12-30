// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! MDX documents: Markdown with JavaScript's `import` and `export` lines
//! and JSX components among its paragraphs, as documentation sites write
//! their pages.
//!
//! Each heading is a part, a namespace under the file named by the
//! heading's text, holding the headings of the levels below it up to the
//! next of its own level or above, so a decision can be laid on a section.
//! A section spans its heading and everything up to the next such heading,
//! blank lines at its end left out. The `import` and `export` blocks, each
//! running from a line opening with either word to the next blank line, as
//! MDX reads them, are read as the JavaScript they are, so an exported
//! function or constant is a part named as a script file's is, its
//! parameters and calls read as a script file's are, and an import
//! written as a path from the file's folder joins the file it names. A
//! component a section writes as a JSX element (`<Chart …>`, `<Icons.Square>`)
//! whose name an import brought in from such a path is a use of that file
//! from the section; a lowercase element is an HTML tag, as MDX reads it.
//!
//! The rest is read by its lines with no grammar: a fenced code block, the
//! YAML frontmatter a file may open with, and a `{…}` expression standing
//! on its own lines hold no heading and no component, and nor does code in
//! backticks. A heading's name is its text with the inline marks that only
//! style it — backticks, asterisks, a link's target, a trailing `{#id}` —
//! left out. Two headings of one name under one section are one part and a
//! duplicate, and the headings under the second, or under one with no name,
//! are no parts, their lines the section's above. Hashes take in each word, so a reflowed paragraph
//! changes none; a heading's signature is its level alone, since its name
//! is its symbol, and its body the words under it.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use niobe_logos_core::link::LinkKind;
use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Symbol};

use crate::language::{Language, Reading};
use crate::reference::{Brings, Candidate, Reference};
use crate::script::{self, Dialect};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`Mdx`] reads a file into.
pub const MDX_PARSER: &str = "mdx/6";

/// The manager a part is named under: a script file's, since an MDX page
/// is a module a bundler compiles beside them.
const MANAGER: &str = "npm";

/// MDX documents, `.mdx`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Mdx;

impl Language for Mdx {
    fn name(&self) -> &str {
        "MDX"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".mdx")
    }

    fn parser(&self) -> &str {
        MDX_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        script::MANIFESTS
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        script::place(path, around)
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        read(source, place, reading)
    }
}

fn read(source: &str, place: &Place, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let lines = lines(source);
    let scan = scan(source, &lines);
    let script = if scan.esm.is_empty() {
        script::read_in("", place, reading, Dialect::JavaScript, &[])?
    } else {
        let blocks = esm_alone(source, &lines, &scan.esm)?;
        script::read_in(&blocks, place, reading, Dialect::JavaScript, &[])?
    };
    let prefix = place
        .module()
        .iter()
        .map(|part| Name::new(part).map(Descriptor::Namespace))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SyntaxError::Name)?;
    let FileItems {
        package,
        module,
        items: mut all,
        references: mut uses,
        duplicates: mut doubled,
        unnamed: script_unnamed,
        endpoints,
        parameters,
        calls,
        ..
    } = script;
    let mut sections = Sections {
        source,
        lines: &lines,
        marks: scan
            .headings
            .iter()
            .map(|heading| {
                (
                    heading.line,
                    (heading.level, heading.last, heading_name(&heading.text)),
                )
            })
            .collect(),
        package: place.package(),
        seen: all.iter().map(|item| item.symbol().clone()).collect(),
        items: Vec::new(),
        duplicates: Vec::new(),
        unnamed: 0,
    };
    sections.read(&scan.headings, &prefix);
    let mut surface = Hasher::new();
    sections.feed(&mut surface, 0..lines.len());
    let Sections {
        items: headings,
        duplicates,
        unnamed,
        ..
    } = sections;
    if reading == Reading::Whole {
        uses.extend(component_uses(&scan, &headings));
    }
    all.extend(headings);
    all.sort_by_key(|item| item.span.bytes.start);
    doubled.extend(duplicates);
    Ok(FileItems {
        package,
        module,
        items: all,
        references: uses,
        surface: surface.finish(),
        duplicates: doubled,
        unnamed: script_unnamed.saturating_add(unnamed),
        endpoints,
        parameters,
        calls,
    })
}

/// Where each line of `source` starts and ends, its line break left out.
fn lines(source: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = 0;
    for (at, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            found.push(start..at);
            start = at.saturating_add(1);
        }
    }
    if start < source.len() {
        found.push(start..source.len());
    }
    found
}

/// A heading: its level, the line it is written on, counted from 0, and its
/// text as written, the marks that make it a heading left out.
#[derive(Debug, Clone)]
struct Heading {
    level: usize,
    line: usize,
    /// The line it ends on: a setext heading's underline, an ATX heading's
    /// own line.
    last: usize,
    text: String,
}

/// A JSX element written outside code: the name it opens with, whether a
/// member of it follows (`<Icons.Square>`), the line it is on, counted from
/// 0, and the byte it starts at.
#[derive(Debug, Clone)]
struct Element {
    name: String,
    member: bool,
    line: usize,
    at: usize,
}

impl Element {
    /// Whether the element is a component rather than an HTML tag, as MDX
    /// tells them: a capital first, or a member of a name.
    fn is_component(&self) -> bool {
        self.member
            || self
                .name
                .starts_with(|first: char| first.is_ascii_uppercase())
    }
}

/// What the lines of a document hold.
#[derive(Debug, Default)]
struct Scan {
    /// The `import` and `export` blocks, each as the lines it runs over,
    /// counted from 0.
    esm: Vec<Range<usize>>,
    headings: Vec<Heading>,
    elements: Vec<Element>,
    /// Each name an import brought in from a path from the file's folder,
    /// and that path.
    imported: HashMap<String, Candidate>,
}

/// What a line is read as, from what the lines above it opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
    Text,
    Frontmatter,
    Fence(u8, usize),
    Esm(usize),
    Expression(usize),
}

fn scan(source: &str, lines: &[Range<usize>]) -> Scan {
    let mut scan = Scan::default();
    let mut within = Within::Text;
    let mut paragraph: Option<(usize, String)> = None;
    for (number, bytes) in lines.iter().enumerate() {
        let line = source.get(bytes.clone()).unwrap_or_default();
        let blank = line.trim().is_empty();
        match within {
            Within::Frontmatter => {
                if line.trim_end() == "---" {
                    within = Within::Text;
                }
                continue;
            }
            Within::Fence(mark, length) => {
                if closes_fence(line, mark, length) {
                    within = Within::Text;
                }
                continue;
            }
            Within::Esm(start) => {
                if blank {
                    scan.esm.push(start..number);
                    within = Within::Text;
                }
                continue;
            }
            Within::Expression(depth) => {
                let depth = braces(line, depth);
                if depth == 0 {
                    within = Within::Text;
                } else {
                    within = Within::Expression(depth);
                }
                continue;
            }
            Within::Text => {}
        }
        if number == 0 && line.trim_start_matches('\u{feff}').trim_end() == "---" {
            within = Within::Frontmatter;
            continue;
        }
        if blank {
            paragraph = None;
            continue;
        }
        let indent = line
            .len()
            .saturating_sub(line.trim_start_matches(' ').len());
        let rest = line.trim_start_matches(' ');
        if let Some((mark, length)) = opens_fence(rest).filter(|_| indent < 4) {
            within = Within::Fence(mark, length);
            paragraph = None;
            continue;
        }
        if indent == 0 && paragraph.is_none() && opens_esm(line) {
            within = Within::Esm(number);
            paragraph = None;
            continue;
        }
        if indent < 4 && rest.starts_with('{') {
            let depth = braces(rest, 0);
            if depth > 0 {
                within = Within::Expression(depth);
            }
            paragraph = None;
            continue;
        }
        if indent < 4
            && let Some((level, text)) = atx(rest)
        {
            scan.headings.push(Heading {
                level,
                line: number,
                last: number,
                text: text.to_owned(),
            });
            paragraph = None;
            continue;
        }
        if indent < 4
            && let Some(level) = setext(rest)
        {
            if let Some((first, text)) = paragraph.take() {
                scan.headings.push(Heading {
                    level,
                    line: first,
                    last: number,
                    text,
                });
            }
            continue;
        }
        elements(line, bytes.start, number, &mut scan.elements);
        paragraph = if opens_other_block(rest) {
            None
        } else {
            match paragraph.take() {
                Some((first, mut text)) => {
                    text.push(' ');
                    text.push_str(rest.trim());
                    Some((first, text))
                }
                None => Some((number, rest.trim().to_owned())),
            }
        };
    }
    if let Within::Esm(start) = within {
        scan.esm.push(start..lines.len());
    }
    for block in &scan.esm {
        let start = lines.get(block.start).map_or(0, |line| line.start);
        let end = block
            .end
            .checked_sub(1)
            .and_then(|last| lines.get(last))
            .map_or(start, |line| line.end);
        imports(
            source.get(start..end).unwrap_or_default(),
            &mut scan.imported,
        );
    }
    scan
}

/// Whether a line opens a block a setext underline cannot make a heading
/// of: a list item, a quote, a table row, or a JSX element.
fn opens_other_block(rest: &str) -> bool {
    let list = rest
        .strip_prefix(['-', '*', '+'])
        .is_some_and(|after| after.is_empty() || after.starts_with([' ', '\t']));
    let numbered = {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0
            && rest
                .get(digits..)
                .is_some_and(|after| after.starts_with(". ") || after.starts_with(") "))
    };
    list || numbered || rest.starts_with(['>', '|', '<'])
}

/// The fence a line opens: three or more backticks or tildes, and a
/// backtick fence's info string holding no backtick.
fn opens_fence(rest: &str) -> Option<(u8, usize)> {
    let mark = *rest.as_bytes().first()?;
    if mark != b'`' && mark != b'~' {
        return None;
    }
    let length = rest.bytes().take_while(|byte| *byte == mark).count();
    let info = rest.get(length..).unwrap_or_default();
    (length >= 3 && !(mark == b'`' && info.contains('`'))).then_some((mark, length))
}

/// Whether a line closes the fence `mark` opened `length` long: as many
/// marks or more, up to three spaces in, and nothing after but spaces.
fn closes_fence(line: &str, mark: u8, length: usize) -> bool {
    let rest = line.trim_start_matches(' ');
    let indent = line.len().saturating_sub(rest.len());
    let marks = rest.bytes().take_while(|byte| *byte == mark).count();
    indent < 4
        && marks >= length
        && rest
            .get(marks..)
            .is_some_and(|after| after.trim().is_empty())
}

/// Whether a line, written from its first column, opens an `import` or an
/// `export` block.
fn opens_esm(line: &str) -> bool {
    ["import", "export"].iter().any(|word| {
        line.strip_prefix(word)
            .and_then(|after| after.chars().next())
            .is_some_and(|next| matches!(next, ' ' | '\t' | '{' | '*'))
    })
}

/// The depth of braces after `line`, from `depth` before it.
fn braces(line: &str, depth: usize) -> usize {
    line.bytes().fold(depth, |depth, byte| match byte {
        b'{' => depth.saturating_add(1),
        b'}' => depth.saturating_sub(1),
        _ => depth,
    })
}

/// An ATX heading's level and text: one to six `#`, then a space or the
/// line's end, a closing run of `#` after a space left out.
fn atx(rest: &str) -> Option<(usize, &str)> {
    let level = rest.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let after = rest.get(level..)?;
    if !(after.is_empty() || after.starts_with([' ', '\t'])) {
        return None;
    }
    let text = after.trim();
    let closed = text.trim_end_matches('#');
    let text = if closed.is_empty() {
        ""
    } else if closed.ends_with([' ', '\t']) {
        closed.trim_end()
    } else {
        text
    };
    Some((level, text))
}

/// The level a setext underline makes the paragraph above it: `=` for one,
/// `-` for two.
fn setext(rest: &str) -> Option<usize> {
    let line = rest.trim_end();
    let mark = *line.as_bytes().first()?;
    let level = match mark {
        b'=' => 1,
        b'-' => 2,
        _ => return None,
    };
    line.bytes().all(|byte| byte == mark).then_some(level)
}

/// The JSX elements `line` opens outside code in backticks, each a `<` and
/// a name, the first of a dotted name.
fn elements(line: &str, start: usize, number: usize, found: &mut Vec<Element>) {
    let bytes = line.as_bytes();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        if byte == b'`' {
            let run = bytes
                .get(at..)
                .unwrap_or_default()
                .iter()
                .take_while(|byte| **byte == b'`')
                .count();
            let after = at.saturating_add(run);
            at = closing_run(bytes, after, run).map_or(after, |end| end.saturating_add(run));
            continue;
        }
        if byte == b'<' {
            let name_start = at.saturating_add(1);
            let length = bytes
                .get(name_start..)
                .unwrap_or_default()
                .iter()
                .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'))
                .count();
            let starts_name = bytes
                .get(name_start)
                .is_some_and(|first| first.is_ascii_alphabetic() || matches!(first, b'_' | b'$'));
            if starts_name
                && let Some(name) = line.get(name_start..name_start.saturating_add(length))
            {
                found.push(Element {
                    name: name.to_owned(),
                    member: bytes.get(name_start.saturating_add(length)) == Some(&b'.'),
                    line: number,
                    at: start.saturating_add(at),
                });
            }
            at = name_start.saturating_add(length);
            continue;
        }
        at = at.saturating_add(1);
    }
}

/// Where a run of exactly `run` backticks next starts at or after `from`.
fn closing_run(bytes: &[u8], from: usize, run: usize) -> Option<usize> {
    let mut at = from;
    while at < bytes.len() {
        if bytes.get(at) == Some(&b'`') {
            let length = bytes
                .get(at..)
                .unwrap_or_default()
                .iter()
                .take_while(|byte| **byte == b'`')
                .count();
            if length == run {
                return Some(at);
            }
            at = at.saturating_add(length);
        } else {
            at = at.saturating_add(1);
        }
    }
    None
}

/// A token of an `import` statement.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token<'s> {
    Word(&'s str),
    Text(&'s str),
    Mark(u8),
}

/// The tokens of a block of JavaScript, comments and template literals
/// left out.
fn tokens(text: &str) -> Vec<Token<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let rest = bytes.get(at..).unwrap_or_default();
        if byte.is_ascii_whitespace() {
            at = at.saturating_add(1);
        } else if rest.starts_with(b"//") {
            at = at.saturating_add(rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len()));
        } else if rest.starts_with(b"/*") {
            at = at.saturating_add(
                rest.windows(2)
                    .skip(2)
                    .position(|window| window == b"*/")
                    .map_or(rest.len(), |end| end.saturating_add(4)),
            );
        } else if matches!(byte, b'\'' | b'"' | b'`') {
            let mut end = at.saturating_add(1);
            while let Some(&inside) = bytes.get(end) {
                if inside == b'\\' {
                    end = end.saturating_add(2);
                } else if inside == byte || (inside == b'\n' && byte != b'`') {
                    break;
                } else {
                    end = end.saturating_add(1);
                }
            }
            if byte != b'`' {
                found.push(Token::Text(
                    text.get(at.saturating_add(1)..end).unwrap_or_default(),
                ));
            }
            at = end.saturating_add(1);
        } else if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || byte >= 0x80 {
            let length = rest
                .iter()
                .take_while(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') || **b >= 0x80
                })
                .count();
            found.push(Token::Word(
                text.get(at..at.saturating_add(length)).unwrap_or_default(),
            ));
            at = at.saturating_add(length);
        } else {
            found.push(Token::Mark(byte));
            at = at.saturating_add(1);
        }
    }
    found
}

/// The names each `import` of `text` brings in from a path from the file's
/// folder: its default, `* as` and named bindings, a `type` one among them.
fn imports(text: &str, imported: &mut HashMap<String, Candidate>) {
    let tokens = tokens(text);
    let mut at = 0;
    while at < tokens.len() {
        if tokens.get(at) != Some(&Token::Word("import"))
            || matches!(
                tokens.get(at.saturating_add(1)),
                Some(Token::Mark(b'(' | b'.'))
            )
        {
            at = at.saturating_add(1);
            continue;
        }
        let clause_start = at.saturating_add(1);
        let mut end = clause_start;
        while end < tokens.len()
            && !matches!(
                tokens.get(end),
                Some(Token::Text(_)) | Some(Token::Mark(b';'))
            )
        {
            end = end.saturating_add(1);
        }
        let path = match tokens.get(end) {
            Some(Token::Text(path)) => script::module_path(path),
            Some(_) | None => None,
        };
        if let Some(path) = path {
            for name in bound(tokens.get(clause_start..end).unwrap_or_default()) {
                imported.insert(name.to_owned(), path.clone());
            }
        }
        at = end.saturating_add(1);
    }
}

/// The local names an import clause binds: `Default`, `* as All`, and each
/// of `{ a, b as c }` by the name after its `as`.
fn bound<'s>(clause: &[Token<'s>]) -> Vec<&'s str> {
    let mut names = Vec::new();
    let mut braced = false;
    let mut at = 0;
    while let Some(token) = clause.get(at) {
        match token {
            Token::Mark(b'{') => braced = true,
            Token::Mark(b'}') => braced = false,
            Token::Word("from") if !braced => break,
            Token::Word("type") if introduces_types(clause.get(at.saturating_add(1))) => {}
            Token::Word("as") => {
                if let Some(Token::Word(local)) = clause.get(at.saturating_add(1)) {
                    names.pop_if(|_| braced);
                    names.push(*local);
                    at = at.saturating_add(1);
                }
            }
            Token::Word(name) => names.push(*name),
            Token::Mark(_) | Token::Text(_) => {}
        }
        at = at.saturating_add(1);
    }
    names
}

/// Whether the token after a `type` makes it the word that marks an import
/// as of types alone, rather than a binding named `type`.
fn introduces_types(next: Option<&Token<'_>>) -> bool {
    match next {
        Some(Token::Word(word)) => *word != "from" && *word != "as",
        Some(Token::Mark(mark)) => matches!(mark, b'{' | b'*'),
        Some(Token::Text(_)) | None => false,
    }
}

/// The uses of what an import brought in from a path that the sections'
/// JSX elements make, each from the narrowest section holding it.
///
/// The sections are in the order they start and nest, and the elements in
/// the order they are written, so one pass over both finds each element's
/// section: those holding the element are a stack, the narrowest on top.
fn component_uses(scan: &Scan, sections: &[Item]) -> Vec<Reference> {
    let mut seen = BTreeSet::new();
    let mut holding: Vec<&Item> = Vec::new();
    let mut next = sections.iter().peekable();
    let mut found = Vec::new();
    for element in scan
        .elements
        .iter()
        .filter(|element| element.is_component())
    {
        while let Some(section) = next.next_if(|section| section.span.bytes.start <= element.at) {
            while holding
                .last()
                .is_some_and(|top| top.span.bytes.end <= section.span.bytes.start)
            {
                holding.pop();
            }
            holding.push(section);
        }
        while holding
            .last()
            .is_some_and(|top| top.span.bytes.end <= element.at)
        {
            holding.pop();
        }
        let Some(candidate) = scan.imported.get(&element.name) else {
            continue;
        };
        if !seen.insert((element.line, element.name.as_str())) {
            continue;
        }
        found.push(Reference {
            from: holding.last().map(|section| section.symbol.clone()),
            kind: LinkKind::References,
            line: element.line.saturating_add(1),
            candidates: vec![candidate.clone()],
            brings: Brings::LastName,
        });
    }
    found
}

/// `source` with every byte outside the `import` and `export` blocks a
/// space and every line break kept, so the script reader reads the blocks
/// where they lie, each line and byte where it is in the page. Handing
/// tree-sitter each block as a range of its own instead took time growing
/// with the square of their count.
fn esm_alone(
    source: &str,
    lines: &[Range<usize>],
    esm: &[Range<usize>],
) -> Result<String, SyntaxError> {
    let mut kept: Vec<u8> = source
        .bytes()
        .map(|byte| if byte == b'\n' { b'\n' } else { b' ' })
        .collect();
    for block in esm {
        for line in lines.get(block.clone()).unwrap_or_default() {
            if let (Some(to), Some(from)) = (kept.get_mut(line.clone()), source.get(line.clone())) {
                to.copy_from_slice(from.as_bytes());
            }
        }
    }
    String::from_utf8(kept).map_err(|_| SyntaxError::Parser)
}

/// A heading's name: its text with the marks that style it left out — a
/// trailing `{#id}`, backticks, asterisks, a backslash escaping a mark or
/// breaking the line, and a link's target or label — and its spaces run
/// together.
fn heading_name(text: &str) -> String {
    let text = match text.rfind("{#") {
        Some(at) if text.trim_end().ends_with('}') => text.get(..at).unwrap_or(text),
        Some(_) | None => text,
    };
    let mut name = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '`' | '*' => {}
            '\\' if characters.peek().is_some_and(char::is_ascii_punctuation) => {
                if let Some(escaped) = characters.next() {
                    name.push(escaped);
                }
            }
            '\\' if characters.peek().is_none_or(|next| next.is_whitespace()) => name.push(' '),
            ']' if matches!(characters.peek(), Some('(' | '[')) => {
                let (open, close) = match characters.peek() {
                    Some('(') => ('(', ')'),
                    Some(_) | None => ('[', ']'),
                };
                let mut depth = 0_usize;
                for inside in characters.by_ref() {
                    match inside {
                        inside if inside == open => depth = depth.saturating_add(1),
                        inside if inside == close => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            '[' | ']' => {}
            other => name.push(other),
        }
    }
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A section open while the headings below it are read: its level, its
/// descriptors, and whether it is a part — a duplicate's is not, nor any
/// under it.
struct Open {
    level: usize,
    descriptors: Vec<Descriptor>,
    symbol: Option<Symbol>,
    item: Option<usize>,
}

struct Sections<'a> {
    source: &'a str,
    lines: &'a [Range<usize>],
    /// Each heading by the line it starts on: its level, the line it ends
    /// on and its name, which is what a section's hashes take in of it.
    marks: HashMap<usize, (usize, usize, String)>,
    package: &'a str,
    seen: BTreeSet<Symbol>,
    items: Vec<Item>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
}

impl Sections<'_> {
    /// Each heading of `headings` as a part under the nearest heading above
    /// it of a higher level, each section closed at the next heading of its
    /// level or above.
    fn read(&mut self, headings: &[Heading], prefix: &[Descriptor]) {
        let mut open: Vec<Open> = Vec::new();
        for heading in headings {
            while open.last().is_some_and(|top| top.level >= heading.level) {
                if let Some(closed) = open.pop() {
                    self.close(&closed, heading.line);
                }
            }
            let parent = open.last();
            let held = parent.is_none_or(|parent| parent.symbol.is_some());
            let mut descriptors = parent.map_or_else(|| prefix.to_vec(), |p| p.descriptors.clone());
            let name = Name::new(&heading_name(&heading.text));
            let (symbol, item) = match (held, name) {
                (false, _) => (None, None),
                (true, Err(_)) => {
                    self.unnamed = self.unnamed.saturating_add(1);
                    (None, None)
                }
                (true, Ok(name)) => {
                    descriptors.push(Descriptor::Namespace(name));
                    let parent = parent.and_then(|parent| parent.symbol.clone());
                    self.part(heading, &descriptors, parent)
                }
            };
            open.push(Open {
                level: heading.level,
                descriptors,
                symbol,
                item,
            });
        }
        while let Some(closed) = open.pop() {
            self.close(&closed, self.lines.len());
        }
    }

    /// The part a heading is, its span to be closed with its section.
    fn part(
        &mut self,
        heading: &Heading,
        descriptors: &[Descriptor],
        parent: Option<Symbol>,
    ) -> (Option<Symbol>, Option<usize>) {
        let symbol = NonEmpty::from_vec(descriptors.to_vec())
            .and_then(|all| Symbol::new(MANAGER, self.package, all).ok());
        let Some(symbol) = symbol else {
            self.unnamed = self.unnamed.saturating_add(1);
            return (None, None);
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return (None, None);
        }
        let line = self.lines.get(heading.line).cloned().unwrap_or(0..0);
        let mut signature = Hasher::new();
        signature.update(b"#");
        signature.update(&[u8::try_from(heading.level).unwrap_or(u8::MAX), 0]);
        self.items.push(Item {
            symbol: symbol.clone(),
            kind: NodeKind::Namespace,
            parent,
            span: Span {
                first_line: heading.line.saturating_add(1),
                last_line: heading.line.saturating_add(1),
                bytes: line.clone(),
            },
            signature: self.source.get(line).unwrap_or_default().trim().to_owned(),
            signature_hash: signature.finish(),
            body_hash: None,
            surface_hash: None,
        });
        (Some(symbol), Some(self.items.len().saturating_sub(1)))
    }

    /// Ends `section`'s span at the last line holding text before the line
    /// `next`, and hashes the words under its heading.
    fn close(&mut self, section: &Open, next: usize) {
        let Some(item) = section.item.and_then(|at| self.items.get_mut(at)) else {
            return;
        };
        let first = item.span.first_line.saturating_sub(1);
        let last = (first..next)
            .rev()
            .find(|line| {
                self.lines
                    .get(*line)
                    .and_then(|bytes| self.source.get(bytes.clone()))
                    .is_some_and(|text| !text.trim().is_empty())
            })
            .unwrap_or(first);
        let end = self
            .lines
            .get(last)
            .map_or(item.span.bytes.end, |line| line.end);
        item.span.last_line = last.saturating_add(1);
        item.span.bytes.end = end;
        let heading_end = self.marks.get(&first).map_or(first, |mark| mark.1);
        let mut body = Hasher::new();
        self.feed(
            &mut body,
            heading_end.saturating_add(1)..last.saturating_add(1),
        );
        if let Some(item) = section.item.and_then(|at| self.items.get_mut(at)) {
            item.body_hash = Some(body.finish());
        }
    }

    /// Feeds `hasher` the words of `lines`, a zero byte after each, each
    /// heading among them as its level and its name, so how it is written
    /// changes no hash.
    fn feed(&self, hasher: &mut Hasher, lines: Range<usize>) {
        let mut line = lines.start;
        while line < lines.end {
            if let Some((level, last, name)) = self.marks.get(&line) {
                hasher.update("#".repeat(*level).as_bytes());
                hasher.update(&[0]);
                for word in name.split_whitespace() {
                    hasher.update(word.as_bytes());
                    hasher.update(&[0]);
                }
                line = last.saturating_add(1);
                continue;
            }
            let text = self
                .lines
                .get(line)
                .and_then(|bytes| self.source.get(bytes.clone()))
                .unwrap_or_default();
            for word in text.split_whitespace() {
                hasher.update(word.as_bytes());
                hasher.update(&[0]);
            }
            line = line.saturating_add(1);
        }
    }
}
