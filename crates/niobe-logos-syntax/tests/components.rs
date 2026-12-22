// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Vue, Svelte and Astro components on the syntax tier: which of a
//! component's scripts are read, with which grammar, and that what is read
//! is placed by the lines and bytes of the whole file.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::{LinkKind, RepoPath};
use niobe_logos_syntax::{
    ASTRO_PARSER, FileItems, Item, Languages, Reading, SVELTE_PARSER, Surroundings, VUE_PARSER,
};

fn read_as(source: &str, file: &str) -> FileItems {
    let file = RepoPath::new(file).expect("the test names a path inside the repository");
    let languages = Languages::built_in();
    let language = languages.of(&file).expect("a component file");
    language
        .read(
            source,
            &language.place(&file, &Surroundings::new("probe")),
            Reading::Whole,
        )
        .expect("a small source within the limit reads")
}

/// The last descriptor of each part read, `increment().` for a function.
fn names(items: &FileItems) -> Vec<String> {
    items
        .items()
        .iter()
        .filter_map(|item| {
            item.symbol()
                .to_string()
                .rsplit('/')
                .next()
                .map(str::to_owned)
        })
        .collect()
}

fn item<'a>(items: &'a FileItems, last: &str) -> &'a Item {
    items
        .items()
        .iter()
        .find(|item| item.symbol().to_string().ends_with(&format!("/{last}")))
        .unwrap_or_else(|| panic!("`{last}` is read: {:?}", names(items)))
}

/// Each import's line and the paths from the file's folder it names.
fn imports(items: &FileItems) -> Vec<(usize, Vec<String>)> {
    items
        .references()
        .iter()
        .filter(|reference| reference.kind() == LinkKind::Imports)
        .map(|reference| {
            let paths = reference
                .candidates()
                .iter()
                .map(|candidate| candidate.path().segments().join("/"))
                .collect();
            (reference.line(), paths)
        })
        .collect()
}

const COUNTER: &str = "\
<template>
  <button @click=\"increment(1)\">{{ count }}</button>
  <script>function inTemplate() {}</script>
</template>

<script setup lang=\"ts\">
import Child from './Child.vue'
const count = 0
function increment(by: number): number {
  return count + by
}
</script>

<script>
export function helper() {}
</script>

<!-- <script>function commented() {}</script> -->
<script src=\"./external.js\">function sourced() {}</script>
<style>
.a { color: red } /* </script> <script>function styled() {}</script> */
</style>
";

#[test]
fn a_vue_components_scripts_are_read_where_they_lie_and_its_template_and_style_are_not() {
    let read = read_as(COUNTER, "src/Counter.vue");
    let found = names(&read);
    for wanted in ["increment().", "helper()."] {
        assert!(
            found.iter().any(|name| name == wanted),
            "{wanted}: {found:?}"
        );
    }
    for unwanted in ["inTemplate().", "commented().", "styled().", "sourced()."] {
        assert!(
            !found.iter().any(|name| name == unwanted),
            "{unwanted}: {found:?}"
        );
    }
    let increment = item(&read, "increment().").span();
    assert_eq!((increment.first_line(), increment.last_line()), (9, 11));
    let text = COUNTER
        .get(increment.bytes())
        .expect("the span is the file's bytes");
    assert!(text.starts_with("function increment"), "{text}");
    assert_eq!(item(&read, "helper().").span().first_line(), 15);
    assert!(
        read.items()[0]
            .symbol()
            .to_string()
            .contains("`Counter.vue`"),
        "the component is named by its file: {found:?}"
    );
    assert_eq!(imports(&read), [(7, vec!["Child.vue".to_owned()])]);
}

#[test]
fn a_svelte_components_instance_and_module_scripts_are_read_and_its_head_is_not() {
    let source = "\
<script context=\"module\" lang=\"ts\">
  export function shared(): void {}
</script>
<script lang=\"ts\">
  import { format } from '../lib/format';
  let n: number = 1;
  function inc() { n += 1 }
</script>
<svelte:head>
  <script>function inHead() {}</script>
</svelte:head>
<button on:click={inc}>{n}</button>
";
    let read = read_as(source, "src/Button.svelte");
    let found = names(&read);
    assert!(found.iter().any(|name| name == "shared()."), "{found:?}");
    assert!(found.iter().any(|name| name == "inc()."), "{found:?}");
    assert!(!found.iter().any(|name| name == "inHead()."), "{found:?}");
    assert_eq!(item(&read, "inc().").span().first_line(), 7);
    assert_eq!(imports(&read), [(5, vec!["../lib/format".to_owned()])]);
}

#[test]
fn an_astro_components_frontmatter_is_read_as_typescript_and_its_client_scripts_are_not() {
    let source = "\
---
import Layout from '../layouts/Layout.astro';
interface Props { title: string }
function title(props: Props): string { return props.title }
---
<Layout>
  <script>function client() {}</script>
</Layout>
";
    let read = read_as(source, "src/pages/index.astro");
    let found = names(&read);
    assert!(found.iter().any(|name| name == "title()."), "{found:?}");
    assert!(found.iter().any(|name| name == "Props#"), "{found:?}");
    assert!(!found.iter().any(|name| name == "client()."), "{found:?}");
    assert_eq!(item(&read, "title().").span().first_line(), 4);
    assert_eq!(
        imports(&read),
        [(2, vec!["../layouts/Layout.astro".to_owned()])]
    );
}

#[test]
fn a_component_with_no_script_holds_no_part_but_itself() {
    for (source, file) in [
        ("<template><p>hi</p></template>\n", "A.vue"),
        ("<p>hi</p>\n<style>p { color: red }</style>\n", "A.svelte"),
        (
            "<p>hi</p>\n<script>function client() {}</script>\n",
            "A.astro",
        ),
        ("<p>hi</p>\n---\nfunction late() {}\n---\n", "B.astro"),
    ] {
        let read = read_as(source, file);
        assert!(
            !names(&read).iter().any(|name| name.ends_with("().")) && read.references().is_empty(),
            "{file}: {:?}",
            names(&read)
        );
    }
}

#[test]
fn a_block_is_read_with_the_grammar_its_lang_names_and_every_block_with_the_strongest() {
    let tsx = "<script lang=\"tsx\">\nexport const view = <div>{1}</div>;\nexport function shown(a: Map<string, number>): number { return 1 }\n</script>\n";
    let read = read_as(tsx, "A.vue");
    assert!(names(&read).iter().any(|name| name == "shown()."));
    let plain = "<script>\nfunction untyped(a) { return a }\n</script>\n";
    assert!(
        names(&read_as(plain, "B.vue"))
            .iter()
            .any(|name| name == "untyped().")
    );
    let mixed = "<script>\nexport function first(a) { return a }\n</script>\n<script setup lang=\"ts\">\nfunction second(b: number): number { return b }\n</script>\n";
    let found = names(&read_as(mixed, "C.vue"));
    assert!(
        found.iter().any(|name| name == "first().") && found.iter().any(|name| name == "second()."),
        "{found:?}"
    );
}

#[test]
fn a_component_is_claimed_by_its_extension_and_read_by_a_parser_of_its_own() {
    let languages = Languages::built_in();
    for (file, name, parser) in [
        ("a/B.vue", "Vue", VUE_PARSER),
        ("a/B.svelte", "Svelte", SVELTE_PARSER),
        ("a/b.astro", "Astro", ASTRO_PARSER),
    ] {
        let path = RepoPath::new(file).expect("a path");
        let language = languages.of(&path).expect("claimed");
        assert_eq!((language.name(), language.parser()), (name, parser));
    }
}
