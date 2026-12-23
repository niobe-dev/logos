// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A component's imports that name no path from its folder, joined through
//! what the repository says they stand for: a tsconfig's `paths`, which a
//! config it extends sets, SvelteKit's `$lib`, and a workspace package's
//! name — each labelled by how it was found, and none where nothing says.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::BTreeSet;

use common::{Scratch, index_into, listed};
use niobe_logos_cli::graph;
use niobe_logos_core::{Known, NodeId};
use niobe_logos_index::Index;
use niobe_logos_syntax::Languages;

const PAGE: &str = "<script lang=\"ts\">\n\
    import Card from \"$lib/Card.svelte\";\n\
    import { press } from \"@ui/button\";\n\
    import { add } from \"@acme/core/math\";\n\
    import { onMount } from \"svelte\";\n\
    import { gone } from \"@ui/missing\";\n\
</script>\n\
<Card />\n";

fn repository() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write(
        "tsconfig.base.json",
        b"{\n  // shared by every package\n  \"compilerOptions\": {\n    \"paths\": { \"@ui/*\": [\"./shared/ui/*\"], },\n  },\n}\n",
    );
    scratch.write(
        "web/tsconfig.json",
        b"{ \"extends\": \"../tsconfig.base.json\" }\n",
    );
    scratch.write("web/svelte.config.js", b"export default {};\n");
    scratch.write("web/src/lib/Card.svelte", b"<p>card</p>\n");
    scratch.write("web/src/routes/Page.svelte", PAGE.as_bytes());
    scratch.write("shared/ui/button.ts", b"export function press(): void {}\n");
    scratch.write(
        "packages/core/package.json",
        b"{ \"name\": \"@acme/core\", \"version\": \"1.0.0\" }\n",
    );
    scratch.write(
        "packages/core/src/math.ts",
        b"export function add(a: number, b: number): number {\n  return a + b;\n}\n",
    );
    scratch.commit_all();
    scratch.age();
    scratch
}

/// Each import the page makes, by the file it reaches and the label of how.
fn page_imports(scratch: &Scratch) -> BTreeSet<(String, String)> {
    let root = scratch.repo().canonicalize().expect("the scratch is there");
    let cache = scratch.cache("cache");
    index_into(&cache, &root, &listed(&root));
    let index = Index::open(&cache).expect("the index opens");
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let graph = loaded.graph(&Languages::built_in()).expect("a graph");
    let from_page = |id: &NodeId| id.to_string().contains("Page.svelte");
    graph
        .uses()
        .iter()
        .filter(|one| from_page(&one.from))
        .map(|one| {
            let label = match &one.known {
                Known::BestEffort(label) => label.as_str().to_owned(),
                Known::Exact => "exact".to_owned(),
            };
            (one.to.to_string(), label)
        })
        .collect()
}

#[test]
fn a_components_imports_are_joined_through_aliases_and_workspace_packages_by_label() {
    let scratch = repository();
    let expected: BTreeSet<(String, String)> = [
        ("web/src/lib/Card.svelte", "import-alias"),
        ("shared/ui/button.ts", "import-alias"),
        ("packages/core/src/math.ts", "workspace-package"),
    ]
    .into_iter()
    .map(|(to, label)| (to.to_owned(), label.to_owned()))
    .collect();
    let imports = page_imports(&scratch);
    let joined: BTreeSet<(String, String)> = imports
        .into_iter()
        .filter(|(_, label)| label.starts_with("import-") || label == "workspace-package")
        .collect();
    assert_eq!(
        joined, expected,
        "`svelte` is no file of the repository's and `@ui/missing` reaches none"
    );
}
