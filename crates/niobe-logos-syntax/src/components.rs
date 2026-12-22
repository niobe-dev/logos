// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Vue, Svelte and Astro components: the script a component file holds,
//! read as the TypeScript or JavaScript it is.
//!
//! A `.vue` or `.svelte` file's `<script>` blocks — Vue's `setup` one and
//! the plain one, Svelte's instance and module ones — are read with the
//! grammar their `lang` names (`ts`, `tsx`, `jsx`, JavaScript where it names
//! none), all of a file's blocks with one grammar, TypeScript's where any is
//! TypeScript; an `.astro` file's frontmatter, between its `---` fences,
//! with TypeScript's. Each block is read where it lies, so a part's lines
//! and bytes are counted from the file's top. The template, a style, a
//! script with a `src` and one inside a Vue `<template>` or a Svelte
//! `<svelte:head>`, which the page runs rather than the component, are not
//! read, nor an Astro component's `<script>` tags, which run in the
//! browser.
//!
//! A part is named as a TypeScript file's is, the file's own name its last
//! module (`` src/`Counter.vue`/increment(). ``): no compiler reads these
//! files, scip-typescript among them, so the names are the ones it would
//! give a script file of that name. The component itself is the file: an
//! import of it names the file's module, as scip-typescript names any
//! module imported, and the graph joins it to the file by the path written,
//! as it does what the component imports by a path from its folder.

use std::ops::Range;

use niobe_logos_core::RepoPath;

use crate::language::{Language, Reading};
use crate::script::{self, Dialect};
use crate::{FileItems, Manifest, Place, Surroundings, SyntaxError};

/// The version of what [`Vue`] reads a file into.
pub const VUE_PARSER: &str = "vue/1";

/// The version of what [`Svelte`] reads a file into.
pub const SVELTE_PARSER: &str = "svelte/1";

/// The version of what [`Astro`] reads a file into.
pub const ASTRO_PARSER: &str = "astro/1";

/// Vue's single-file components, `.vue`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Vue;

/// Svelte's components, `.svelte`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Svelte;

/// Astro's components and pages, `.astro`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Astro;

impl Language for Vue {
    fn name(&self) -> &str {
        "Vue"
    }
    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".vue")
    }
    fn parser(&self) -> &str {
        VUE_PARSER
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
        read(source, place, reading, &scripts(source, "template"))
    }
}

impl Language for Svelte {
    fn name(&self) -> &str {
        "Svelte"
    }
    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".svelte")
    }
    fn parser(&self) -> &str {
        SVELTE_PARSER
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
        read(source, place, reading, &scripts(source, "svelte:head"))
    }
}

impl Language for Astro {
    fn name(&self) -> &str {
        "Astro"
    }
    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".astro")
    }
    fn parser(&self) -> &str {
        ASTRO_PARSER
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
        let blocks: Vec<Block> = frontmatter(source)
            .map(|content| Block {
                content,
                dialect: Dialect::TypeScript,
            })
            .into_iter()
            .collect();
        read(source, place, reading, &blocks)
    }
}

/// A script a component holds: where its text is, and its grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Block {
    content: Range<usize>,
    dialect: Dialect,
}

/// Every block of `source` read with one grammar, where each lies; a file
/// holding none holds no part.
fn read(
    source: &str,
    place: &Place,
    reading: Reading,
    blocks: &[Block],
) -> Result<FileItems, SyntaxError> {
    let ranges: Vec<tree_sitter::Range> = blocks
        .iter()
        .filter(|block| !block.content.is_empty())
        .map(|block| range(source, &block.content))
        .collect();
    if ranges.is_empty() {
        return script::read_in("", place, reading, Dialect::TypeScript, &[]);
    }
    let dialect = [Dialect::Tsx, Dialect::TypeScript]
        .into_iter()
        .find(|wanted| blocks.iter().any(|block| block.dialect == *wanted))
        .unwrap_or(Dialect::JavaScript);
    script::read_in(source, place, reading, dialect, &ranges)
}

/// `bytes` of `source` as a range tree-sitter reads alone.
fn range(source: &str, bytes: &Range<usize>) -> tree_sitter::Range {
    let point = |at: usize| {
        let before = source.as_bytes().get(..at).unwrap_or_default();
        let row = before.iter().filter(|byte| **byte == b'\n').count();
        let column = before
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(at, |newline| at.saturating_sub(newline).saturating_sub(1));
        tree_sitter::Point { row, column }
    };
    tree_sitter::Range {
        start_byte: bytes.start,
        end_byte: bytes.end,
        start_point: point(bytes.start),
        end_point: point(bytes.end),
    }
}

/// The `<script>` blocks of a Vue or Svelte file outside every `nest`
/// element — a Vue `<template>`, a Svelte `<svelte:head>` — and outside
/// comments, each block's text running to the first `</script` after it, as
/// HTML ends one. A `<style>`'s text is passed over whole.
fn scripts(source: &str, nest: &str) -> Vec<Block> {
    let bytes = source.as_bytes();
    let mut found = Vec::new();
    let mut depth = 0_usize;
    let mut at = 0;
    while let Some(open) = find(bytes, at, b"<") {
        if bytes
            .get(open..)
            .is_some_and(|rest| rest.starts_with(b"<!--"))
        {
            at = find(bytes, open.saturating_add(4), b"-->")
                .map_or(bytes.len(), |end| end.saturating_add(3));
            continue;
        }
        let closing = bytes.get(open.saturating_add(1)) == Some(&b'/');
        let name_start = open.saturating_add(1).saturating_add(usize::from(closing));
        let name_end = name_start.saturating_add(
            bytes
                .get(name_start..)
                .unwrap_or_default()
                .iter()
                .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b':' || **byte == b'-')
                .count(),
        );
        if name_end == name_start {
            at = open.saturating_add(1);
            continue;
        }
        let name = source
            .get(name_start..name_end)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let Some(tag_end) = tag_end(bytes, name_end) else {
            break;
        };
        let attributes = source
            .get(name_end..tag_end.saturating_sub(1))
            .unwrap_or_default();
        let empty = attributes.trim_end().ends_with('/');
        if name == nest {
            if closing {
                depth = depth.saturating_sub(1);
            } else if !empty {
                depth = depth.saturating_add(1);
            }
            at = tag_end;
            continue;
        }
        if !closing && !empty && (name == "script" || name == "style") {
            let close = find_closing(bytes, tag_end, name.as_bytes()).unwrap_or(bytes.len());
            if name == "script" && depth == 0 && attribute(attributes, "src").is_none() {
                found.push(Block {
                    content: tag_end..close,
                    dialect: dialect(attribute(attributes, "lang").flatten().as_deref()),
                });
            }
            at = close;
            continue;
        }
        at = tag_end;
    }
    found
}

/// The grammar a `lang` names.
fn dialect(lang: Option<&str>) -> Dialect {
    match lang.map(str::to_ascii_lowercase).as_deref() {
        Some("ts" | "typescript") => Dialect::TypeScript,
        Some("tsx") => Dialect::Tsx,
        Some(_) | None => Dialect::JavaScript,
    }
}

/// Where the tag whose name ends at `from` closes, just past its `>`: a
/// `>` inside a quoted value does not close it.
fn tag_end(bytes: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'>' => return Some(at.saturating_add(1)),
            b'"' | b'\'' => {
                at = find(bytes, at.saturating_add(1), &[*byte])?.saturating_add(1);
            }
            _ => at = at.saturating_add(1),
        }
    }
    None
}

/// The value of the attribute `wanted` among a tag's `attributes`, lowercase
/// names compared: `Some(None)` where it is written with no value.
fn attribute(attributes: &str, wanted: &str) -> Option<Option<String>> {
    let mut rest = attributes;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let name_length = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(name_length);
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('=') {
            Some(value) => {
                let value = value.trim_start();
                match value.chars().next() {
                    Some(quote @ ('"' | '\'')) => {
                        let inner = &value[1..];
                        let end = inner.find(quote).unwrap_or(inner.len());
                        (
                            Some(inner[..end].to_owned()),
                            inner.get(end.saturating_add(1)..).unwrap_or_default(),
                        )
                    }
                    _ => {
                        let end = value.find(char::is_whitespace).unwrap_or(value.len());
                        (Some(value[..end].to_owned()), &value[end..])
                    }
                }
            }
            None => (None, after),
        };
        if name.eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
        if next.len() == rest.len() {
            return None;
        }
        rest = next;
    }
}

/// The text between an Astro file's frontmatter fences: a `---` line opening
/// the file, blank lines aside, and the next `---` line.
fn frontmatter(source: &str) -> Option<Range<usize>> {
    let mut at = usize::from(source.starts_with('\u{feff}')) * '\u{feff}'.len_utf8();
    let mut lines = source.get(at..)?.split_inclusive('\n');
    let mut opened = None;
    for line in lines.by_ref() {
        at = at.saturating_add(line.len());
        match line.trim() {
            "" => {}
            "---" => {
                opened = Some(at);
                break;
            }
            _ => return None,
        }
    }
    let start = opened?;
    for line in lines {
        if line.trim() == "---" {
            return Some(start..at);
        }
        at = at.saturating_add(line.len());
    }
    None
}

/// Where `needle` next starts in `bytes` at or after `from`.
fn find(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    let haystack = bytes.get(from..)?;
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from.saturating_add(offset))
}

/// Where the closing tag of `name` next starts, `</` and the name in any
/// case followed by no further name character.
fn find_closing(bytes: &[u8], from: usize, name: &[u8]) -> Option<usize> {
    let mut at = from;
    loop {
        let open = find(bytes, at, b"</")?;
        let after = open.saturating_add(2);
        let written = bytes.get(after..after.saturating_add(name.len()))?;
        let next = bytes.get(after.saturating_add(name.len()));
        if written.eq_ignore_ascii_case(name)
            && !next.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        {
            return Some(open);
        }
        at = after;
    }
}
