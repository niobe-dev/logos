// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The copyright header every file carries, and which files are exempt.
//!
//! A file type with neither a rule nor an exemption is reported rather than
//! skipped, so a new kind of file forces a decision instead of slipping through
//! without a header.

use std::path::Path;

/// The first line of every header.
pub const LICENSE_LINE: &str = "SPDX-License-Identifier: Apache-2.0";

/// The second line of every header.
pub const COPYRIGHT_LINE: &str = "Copyright (c) Viacheslav Shynkarenko";

/// Files at the workspace root that cannot carry a header: the license text
/// itself, a file that must hold nothing but an import, and the lockfile cargo
/// rewrites. Exempt there only: a `CLAUDE.md` anywhere else is markdown like
/// any other.
const EXEMPT_AT_ROOT: &[&str] = &["LICENSE", "CLAUDE.md", "Cargo.lock"];

/// How a file carries the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The two lines, each behind this line-comment prefix.
    LineComment(&'static str),
    /// The two lines inside a leading `<!--` … `-->` block.
    HtmlComment,
    /// The `<!--` … `-->` block directly under a YAML frontmatter, which the
    /// tool that reads a skill or agent definition under `.claude/` takes
    /// from the file's first line, so nothing may come before it.
    Frontmatter,
    /// The two lines behind `# `, under the `#!` line, which the kernel only
    /// honours as the very first line of the file.
    Script,
    /// The two lines behind `// `, under the `<?php` line, since PHP prints
    /// whatever comes before its opening tag as the page's own text.
    Php,
    /// The two lines inside a leading `{/*` … `*/}` block, the comment MDX
    /// takes where it takes no HTML comment, directly under the YAML
    /// frontmatter where the file has one, since MDX reads frontmatter only
    /// on the file's first line.
    Expression,
    /// The format has no comments, or its bytes are compared exactly.
    Exempt,
}

/// The rule for a path relative to the workspace root, or `None` when no rule
/// covers its file type.
pub fn rule_for(path: &str) -> Option<Rule> {
    let name = path.rsplit('/').next().unwrap_or(path);

    // A snapshot is a picture compared cell for cell — as text, or as the SVG
    // the README shows — and a recorded output
    // under `fixtures/` is read against the byte count recorded beside it. A
    // JSON or JSON Lines file under `fixtures/` is one a CLI wrote, and JSON
    // has no comments, which is also why a published JSON Schema carries
    // none.
    let is_fixture = path.contains("/tests/fixtures/");
    let is_recorded_text = (path.contains("/tests/snapshots/") || is_fixture)
        && (name.ends_with(".txt") || name.ends_with(".svg"));
    let is_recorded_json = is_fixture && (name.ends_with(".json") || name.ends_with(".jsonl"));
    // An index a SCIP indexer wrote is bytes of a protocol buffer, which
    // have nowhere for a comment.
    let is_recorded_index = is_fixture && name.ends_with(".scip");
    // A grammar's WebAssembly is bytes as its project published them, and
    // the licence it came with is kept as its authors wrote it.
    let is_published = is_fixture && (name.ends_with(".wasm") || name.starts_with("LICENSE-"));
    let is_schema = path.starts_with("schema/") && name.ends_with(".schema.json");
    if (path == name && EXEMPT_AT_ROOT.contains(&name))
        || is_recorded_text
        || is_recorded_json
        || is_recorded_index
        || is_published
        || is_schema
    {
        return Some(Rule::Exempt);
    }
    if name == ".gitignore" || name == ".gitattributes" {
        return Some(Rule::LineComment("# "));
    }
    if name == "go.mod" {
        return Some(Rule::LineComment("// "));
    }

    let is_agent_definition = path.starts_with(".claude/");
    match Path::new(name).extension().and_then(|e| e.to_str()) {
        Some(
            "rs" | "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "go" | "java"
            | "kt" | "swift" | "m" | "proto" | "c" | "h" | "cc" | "cpp" | "hpp" | "cs" | "prisma",
        ) => Some(Rule::LineComment("// ")),
        Some("toml" | "yml" | "yaml" | "py" | "graphql" | "gql") => Some(Rule::LineComment("# ")),
        Some("lua" | "sql") => Some(Rule::LineComment("-- ")),
        Some("md") if is_agent_definition => Some(Rule::Frontmatter),
        Some("md" | "vue") => Some(Rule::HtmlComment),
        Some("sh") => Some(Rule::Script),
        Some("php") => Some(Rule::Php),
        Some("mdx") => Some(Rule::Expression),
        _ => None,
    }
}

/// Whether `contents` opens with the header `rule` asks for, followed by a
/// blank line.
pub fn has_header(rule: Rule, contents: &str) -> bool {
    let mut lines = contents.lines();
    let expected: Vec<String> = match rule {
        Rule::Exempt => return true,
        Rule::Script => match lines.next() {
            Some(shebang) if shebang.starts_with("#!") => {
                vec![format!("# {LICENSE_LINE}"), format!("# {COPYRIGHT_LINE}")]
            }
            _ => return false,
        },
        Rule::Php => match lines.next() {
            Some("<?php") => vec![format!("// {LICENSE_LINE}"), format!("// {COPYRIGHT_LINE}")],
            _ => return false,
        },
        Rule::LineComment(prefix) => vec![
            format!("{prefix}{LICENSE_LINE}"),
            format!("{prefix}{COPYRIGHT_LINE}"),
        ],
        Rule::HtmlComment => html_comment_header(),
        Rule::Expression => {
            if contents.starts_with("---\n")
                && (!skip_frontmatter(&mut lines) || lines.next() != Some(""))
            {
                return false;
            }
            vec![
                "{/*".to_owned(),
                LICENSE_LINE.to_owned(),
                COPYRIGHT_LINE.to_owned(),
                "*/}".to_owned(),
            ]
        }
        Rule::Frontmatter => {
            if !skip_frontmatter(&mut lines) || lines.next() != Some("") {
                return false;
            }
            html_comment_header()
        }
    };

    expected
        .iter()
        .all(|line| lines.next() == Some(line.as_str()))
        && lines.next() == Some("")
}

fn html_comment_header() -> Vec<String> {
    vec![
        "<!--".to_owned(),
        LICENSE_LINE.to_owned(),
        COPYRIGHT_LINE.to_owned(),
        "-->".to_owned(),
    ]
}

/// Consumes a YAML frontmatter — a `---` line, then everything up to and
/// including the next — and says whether there was one to consume.
fn skip_frontmatter<'a>(lines: &mut impl Iterator<Item = &'a str>) -> bool {
    lines.next() == Some("---") && lines.any(|line| line == "---")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUST_HEADER: &str = "// SPDX-License-Identifier: Apache-2.0\n\
                               // Copyright (c) Viacheslav Shynkarenko\n\n";

    #[test]
    fn each_file_type_gets_its_comment_syntax() {
        assert_eq!(
            rule_for("crates/niobe-logos-core/src/lib.rs"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(rule_for("Cargo.toml"), Some(Rule::LineComment("# ")));
        assert_eq!(
            rule_for(".github/workflows/ci.yml"),
            Some(Rule::LineComment("# "))
        );
        assert_eq!(rule_for(".gitignore"), Some(Rule::LineComment("# ")));
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/tsshapes/lib/a.cjs"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(rule_for(".gitattributes"), Some(Rule::LineComment("# ")));
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/goshapes/shapes/shape.go"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/goshapes/go.mod"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-scip/tests/fixtures/javacalls/src/main/java/App.java"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-scip/tests/fixtures/javakotlin/src/Shape.kt"),
            Some(Rule::LineComment("// "))
        );
        for file in [
            "c/counter.c",
            "c/counter.h",
            "src/shape.cc",
            "src/shape.cpp",
            "src/shape.hpp",
        ] {
            assert_eq!(
                rule_for(&format!(
                    "crates/niobe-logos-syntax/tests/fixtures/cppshapes/{file}"
                )),
                Some(Rule::LineComment("// ")),
                "{file}"
            );
        }
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/csshapes/src/Odd.cs"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(
            rule_for("bench/01-last-n/files/items.py"),
            Some(Rule::LineComment("# "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/protoshapes/shapes.proto"),
            Some(Rule::LineComment("// "))
        );
        for file in ["schema.graphql", "query.gql"] {
            assert_eq!(
                rule_for(&format!(
                    "crates/niobe-logos-syntax/tests/fixtures/graphqlshapes/{file}"
                )),
                Some(Rule::LineComment("# ")),
                "{file}"
            );
        }
        assert_eq!(rule_for("AGENTS.md"), Some(Rule::HtmlComment));
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/routes/web/src/Gallery.vue"),
            Some(Rule::HtmlComment)
        );
    }

    #[test]
    fn files_that_cannot_carry_a_header_are_exempt() {
        assert_eq!(rule_for("LICENSE"), Some(Rule::Exempt));
        assert_eq!(rule_for("CLAUDE.md"), Some(Rule::Exempt));
        assert_eq!(rule_for("Cargo.lock"), Some(Rule::Exempt));
        assert_eq!(
            rule_for("crates/niobe-logos-core/tests/fixtures/claude-session.jsonl"),
            Some(Rule::Exempt)
        );
        assert_eq!(
            rule_for("crates/niobe-logos-scip/tests/fixtures/calls/index.scip"),
            Some(Rule::Exempt)
        );
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/lua/tree-sitter-lua.wasm"),
            Some(Rule::Exempt)
        );
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/lua/LICENSE-tree-sitter-lua"),
            Some(Rule::Exempt)
        );
        assert_eq!(rule_for("crates/niobe-logos-syntax/src/grammar.wasm"), None);
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/lua/shapes.lua"),
            Some(Rule::LineComment("-- "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/sqlshapes/schema.sql"),
            Some(Rule::LineComment("-- "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/prismashapes/schema.prisma"),
            Some(Rule::LineComment("// "))
        );
        assert_eq!(
            rule_for("crates/niobe-logos-cli/tests/snapshots/empty-80x24.txt"),
            Some(Rule::Exempt)
        );
        assert_eq!(
            rule_for("crates/niobe-logos-cli/tests/snapshots/cyber-120x30.svg"),
            Some(Rule::Exempt)
        );
        assert_eq!(rule_for("schema/cost.schema.json"), Some(Rule::Exempt));
        assert_eq!(
            rule_for("crates/niobe-logos-cli/src/cost.schema.json"),
            None
        );
        assert_eq!(
            rule_for("crates/niobe-logos-cli/tests/fixtures/tool-results/run.txt"),
            Some(Rule::Exempt)
        );
        assert_eq!(
            rule_for(
                "crates/niobe-logos-cli/tests/fixtures/transcripts/s/subagents/agent-a.meta.json"
            ),
            Some(Rule::Exempt)
        );
        assert_eq!(rule_for("crates/niobe-logos-cli/src/notes.txt"), None);
        assert_eq!(rule_for("crates/niobe-logos-cli/src/palette.json"), None);
    }

    #[test]
    fn an_exempt_name_is_exempt_only_where_the_exemption_is_for() {
        assert_eq!(
            rule_for("crates/niobe-logos-core/CLAUDE.md"),
            Some(Rule::HtmlComment)
        );
        assert_eq!(rule_for("crates/niobe-logos-core/src/data.jsonl"), None);
        assert_eq!(rule_for("crates/niobe-logos-scip/src/index.scip"), None);
        assert_eq!(rule_for("crates/niobe-logos-core/LICENSE"), None);
        assert_eq!(rule_for("xtask/Cargo.lock"), None);
    }

    #[test]
    fn an_mdx_file_carries_the_header_in_an_expression_under_any_frontmatter() {
        let header = "{/*\nSPDX-License-Identifier: Apache-2.0\n\
                      Copyright (c) Viacheslav Shynkarenko\n*/}\n\n";
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/mdxshapes/docs/intro.mdx"),
            Some(Rule::Expression)
        );
        assert!(has_header(Rule::Expression, &format!("{header}# Intro\n")));
        assert!(has_header(
            Rule::Expression,
            &format!("---\ntitle: Intro\n---\n\n{header}# Intro\n")
        ));
        assert!(!has_header(
            Rule::Expression,
            &format!("---\ntitle: Intro\n---\n{header}")
        ));
        assert!(!has_header(Rule::Expression, "<!--\nSPDX\n-->\n\n"));
    }

    #[test]
    fn a_shell_script_carries_the_header_under_its_shebang() {
        assert_eq!(rule_for("install.sh"), Some(Rule::Script));
        let file = "#!/bin/sh\n# SPDX-License-Identifier: Apache-2.0\n\
                    # Copyright (c) Viacheslav Shynkarenko\n\nset -eu\n";
        assert!(has_header(Rule::Script, file));
        assert!(!has_header(Rule::Script, "#!/bin/sh\nset -eu\n"));
        assert!(!has_header(
            Rule::Script,
            "# SPDX-License-Identifier: Apache-2.0\n\
             # Copyright (c) Viacheslav Shynkarenko\n\nset -eu\n"
        ));
    }

    #[test]
    fn a_php_file_carries_the_header_under_its_opening_tag() {
        assert_eq!(
            rule_for("crates/niobe-logos-syntax/tests/fixtures/phpshapes/src/Shape.php"),
            Some(Rule::Php)
        );
        let file = "<?php\n// SPDX-License-Identifier: Apache-2.0\n\
                    // Copyright (c) Viacheslav Shynkarenko\n\nnamespace App;\n";
        assert!(has_header(Rule::Php, file));
        assert!(!has_header(Rule::Php, "<?php\nnamespace App;\n"));
        assert!(!has_header(
            Rule::Php,
            "// SPDX-License-Identifier: Apache-2.0\n\
             // Copyright (c) Viacheslav Shynkarenko\n\n<?php\n"
        ));
    }

    #[test]
    fn a_skill_or_agent_definition_carries_the_header_under_its_frontmatter() {
        assert_eq!(
            rule_for(".claude/skills/logos-task/SKILL.md"),
            Some(Rule::Frontmatter)
        );
        assert_eq!(
            rule_for(".claude/agents/lead-rust-engineer.md"),
            Some(Rule::Frontmatter)
        );
        // Markdown anywhere else still opens with the header.
        assert_eq!(rule_for("PRINCIPLES.md"), Some(Rule::HtmlComment));
        assert_eq!(rule_for("docs/.claude/notes.md"), Some(Rule::HtmlComment));

        let file = "---\nname: logos-task\ndescription: one line\n---\n\n<!--\n\
                    SPDX-License-Identifier: Apache-2.0\n\
                    Copyright (c) Viacheslav Shynkarenko\n-->\n\n# Logos task\n";
        assert!(has_header(Rule::Frontmatter, file));
        // The header goes directly under the frontmatter, with a blank line
        // between, and may not come first: the tool reads the frontmatter
        // from the first line.
        let header_first = "<!--\nSPDX-License-Identifier: Apache-2.0\n\
                            Copyright (c) Viacheslav Shynkarenko\n-->\n\n---\nname: x\n---\n";
        assert!(!has_header(Rule::Frontmatter, header_first));
        assert!(!has_header(
            Rule::Frontmatter,
            "---\nname: x\n---\n\n# No header\n"
        ));
        assert!(!has_header(Rule::Frontmatter, "---\nname: x\n"));
    }

    #[test]
    fn an_unknown_file_type_has_no_rule() {
        assert_eq!(rule_for("assets/logo.png"), None);
        assert_eq!(rule_for("notes.txt"), None);
    }

    #[test]
    fn a_rust_file_with_the_header_passes() {
        let file = format!("{RUST_HEADER}//! Docs.\n");
        assert!(has_header(Rule::LineComment("// "), &file));
    }

    #[test]
    fn a_missing_or_partial_header_fails() {
        assert!(!has_header(Rule::LineComment("// "), "//! Docs.\n"));
        assert!(!has_header(
            Rule::LineComment("// "),
            "// SPDX-License-Identifier: Apache-2.0\n\n//! Docs.\n"
        ));
    }

    #[test]
    fn the_header_must_be_followed_by_a_blank_line() {
        let file = RUST_HEADER.trim_end().to_owned() + "\n//! Docs.\n";
        assert!(!has_header(Rule::LineComment("// "), &file));
    }

    #[test]
    fn a_markdown_header_sits_in_an_html_comment() {
        let file = "<!--\nSPDX-License-Identifier: Apache-2.0\n\
                    Copyright (c) Viacheslav Shynkarenko\n-->\n\n# Title\n";
        assert!(has_header(Rule::HtmlComment, file));
        assert!(!has_header(Rule::HtmlComment, "# Title\n"));
    }
}
