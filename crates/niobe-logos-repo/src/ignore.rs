// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A `.gitignore` read as git reads one, for a folder git does not answer
//! for: what a project says is not its source it says there whether or not
//! it is in a repository yet.

/// The rules of one ignore file, in the order written.
#[derive(Debug, Default)]
pub(crate) struct Rules(Vec<Rule>);

/// One line of an ignore file.
#[derive(Debug)]
struct Rule {
    /// It takes back what an earlier line ignored (`!`).
    kept: bool,
    /// It is about directories alone (a `/` at its end).
    directories: bool,
    pattern: Pattern,
}

#[derive(Debug)]
enum Pattern {
    /// No `/` but at its end: held against the name, at any depth.
    Name(Vec<u8>),
    /// Held against the path from the file's own directory, part by part.
    Path(Vec<Part>),
}

/// One part of a path pattern.
#[derive(Debug)]
enum Part {
    /// `**`: any number of parts, or, last, anything inside.
    Any,
    /// A glob one part is held against.
    One(Vec<u8>),
}

impl Rules {
    /// Reads the bytes of an ignore file; a line that is no rule is none.
    pub(crate) fn read(bytes: &[u8]) -> Self {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        Self(
            bytes
                .split(|byte| *byte == b'\n')
                .filter_map(Rule::read)
                .collect(),
        )
    }

    /// Whether what is at `path`, its parts from the file's own directory,
    /// is ignored; `None` where no rule is about it. The last rule about it
    /// decides.
    pub(crate) fn ignores(&self, path: &[&str], directory: bool) -> Option<bool> {
        self.0
            .iter()
            .rev()
            .find(|rule| (directory || !rule.directories) && rule.pattern.holds(path))
            .map(|rule| !rule.kept)
    }
}

impl Rule {
    fn read(line: &[u8]) -> Option<Self> {
        let line = without_trailing_spaces(line.strip_suffix(b"\r").unwrap_or(line));
        if line.starts_with(b"#") {
            return None;
        }
        let (kept, line) = match line.strip_prefix(b"!") {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        let (directories, line) = match line.strip_suffix(b"/") {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        if line.is_empty() {
            return None;
        }
        let pattern = match line.contains(&b'/') {
            false => Pattern::Name(line.to_vec()),
            true => Pattern::Path(
                line.strip_prefix(b"/")
                    .unwrap_or(line)
                    .split(|byte| *byte == b'/')
                    .map(|part| match part {
                        b"**" => Part::Any,
                        glob => Part::One(glob.to_vec()),
                    })
                    .collect(),
            ),
        };
        Some(Self {
            kept,
            directories,
            pattern,
        })
    }
}

/// `line` without the spaces at its end, but for one a `\` keeps.
fn without_trailing_spaces(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|byte| *byte != b' ')
        .map_or(0, |at| at + 1);
    let slashes = line[..end]
        .iter()
        .rev()
        .take_while(|byte| **byte == b'\\')
        .count();
    let kept = usize::from(slashes % 2 == 1 && end < line.len());
    &line[..end + kept]
}

impl Pattern {
    fn holds(&self, path: &[&str]) -> bool {
        match self {
            Self::Name(glob) => path
                .last()
                .is_some_and(|name| matches(glob, name.as_bytes())),
            Self::Path(parts) => parts_match(parts, path),
        }
    }
}

/// Whether `pattern` holds the whole of `path`. Going back to the last
/// `**` alone is enough, as it is to the last `*` in [`matches`], so the
/// time is at most the product of the two lengths.
fn parts_match(pattern: &[Part], path: &[&str]) -> bool {
    let (mut at, mut part) = (0, 0);
    let mut back: Option<(usize, usize)> = None;
    while part < path.len() {
        match pattern.get(at) {
            Some(Part::Any) => {
                if at + 1 == pattern.len() {
                    return true;
                }
                back = Some((at + 1, part));
                at += 1;
                continue;
            }
            Some(Part::One(glob)) if matches(glob, path[part].as_bytes()) => {
                at += 1;
                part += 1;
                continue;
            }
            Some(Part::One(_)) | None => {}
        }
        let Some((after, from)) = back else {
            return false;
        };
        back = Some((after, from + 1));
        at = after;
        part = from + 1;
    }
    // A `**` left at the end is about what is inside, not about this.
    at == pattern.len()
}

/// Whether `glob` holds the whole of `name`: `*`, `?`, `[…]` and `\`, by
/// bytes, as git's own matching goes.
fn matches(glob: &[u8], name: &[u8]) -> bool {
    let (mut at, mut byte) = (0, 0);
    let mut back: Option<(usize, usize)> = None;
    while byte < name.len() {
        if glob.get(at) == Some(&b'*') {
            at += 1;
            back = Some((at, byte));
            continue;
        }
        if let Some(next) = one(glob, at, name[byte]) {
            at = next;
            byte += 1;
            continue;
        }
        let Some((after, from)) = back else {
            return false;
        };
        back = Some((after, from + 1));
        at = after;
        byte = from + 1;
    }
    glob[at..].iter().all(|byte| *byte == b'*')
}

/// Where `glob` goes on after what is at `at` held `byte`, or `None` where
/// it does not.
fn one(glob: &[u8], at: usize, byte: u8) -> Option<usize> {
    match *glob.get(at)? {
        b'?' => Some(at + 1),
        b'\\' => (*glob.get(at + 1)? == byte).then_some(at + 2),
        b'[' => {
            let (held, next) = set(glob, at + 1, byte)?;
            held.then_some(next)
        }
        plain => (plain == byte).then_some(at + 1),
    }
}

/// Whether the set opened before `at` holds `byte`, and where the glob goes
/// on after it; `None` for a set never closed, which holds nothing.
fn set(glob: &[u8], mut at: usize, byte: u8) -> Option<(bool, usize)> {
    let negated = matches!(glob.get(at), Some(b'!' | b'^'));
    at += usize::from(negated);
    let first = at;
    let mut held = false;
    loop {
        let here = *glob.get(at)?;
        if here == b']' && at > first {
            return Some((held != negated, at + 1));
        }
        if here == b'[' && glob.get(at + 1) == Some(&b':') {
            let rest = &glob[at + 2..];
            let end = rest.windows(2).position(|pair| pair == b":]")?;
            held |= class(&rest[..end], byte)?;
            at += end + 4;
            continue;
        }
        let (low, next) = literal(glob, at)?;
        at = next;
        let high = match (glob.get(at), glob.get(at + 1)) {
            (Some(b'-'), Some(end)) if *end != b']' => {
                let (high, next) = literal(glob, at + 1)?;
                at = next;
                high
            }
            _ => low,
        };
        // Git holds a range's first byte even where the range runs backwards.
        held |= byte == low || (low..=high).contains(&byte);
    }
}

/// The byte written at `at`, a `\` before it taken off, and what follows.
fn literal(glob: &[u8], at: usize) -> Option<(u8, usize)> {
    match *glob.get(at)? {
        b'\\' => Some((*glob.get(at + 1)?, at + 2)),
        plain => Some((plain, at + 1)),
    }
}

/// Whether `byte` is in the class called `name`; `None` where there is no
/// such class.
fn class(name: &[u8], byte: u8) -> Option<bool> {
    Some(match name {
        b"alnum" => byte.is_ascii_alphanumeric(),
        b"alpha" => byte.is_ascii_alphabetic(),
        b"blank" => matches!(byte, b' ' | b'\t'),
        b"cntrl" => byte.is_ascii_control(),
        b"digit" => byte.is_ascii_digit(),
        b"graph" => byte.is_ascii_graphic(),
        b"lower" => byte.is_ascii_lowercase(),
        b"print" => byte.is_ascii_graphic() || byte == b' ',
        b"punct" => byte.is_ascii_punctuation(),
        b"space" => byte.is_ascii_whitespace() || byte == 0x0b,
        b"upper" => byte.is_ascii_uppercase(),
        b"xdigit" => byte.is_ascii_hexdigit(),
        _ => return None,
    })
}
