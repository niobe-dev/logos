<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `mdxshapes` fixture

Two MDX pages small enough to read whole, for `tests/mdx.rs`: a page with YAML frontmatter,
imports of components and data, two exports, headings of three levels in both forms, and headings
and components inside code, inline code and an expression; and a page whose sections repeat a
heading. Everything below was written by hand from the source, never from the reader's output, and
`tests/mdx.rs` reads these tables and compares the syntax tier against them. After changing a
source file, work the tables out again by reading it.

Every symbol is under the manager `npm` in the package `.`, as a script file with no
`package.json` above it is, under the namespaces of its folder and its own name. A heading is a
namespace named by its text, with backticks, asterisks, a link's target and a trailing `{#id}`
left out, under the nearest heading above it of a higher level. A section spans its heading — a
setext heading's from the paragraph line above its underline — to the last line holding text
before the next heading of its level or above. An exported function is a part as in a script file;
`export const meta`, an object, is none. Lines are counted from 1, the frontmatter and the
copyright header among them.

## Files

| File |
| --- |
| `docs/intro.mdx` |
| `docs/guide.mdx` |

## Nodes of `docs/intro.mdx`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm . . docs/`intro.mdx`/Tip().`` | function | file | 17-19 |
| ``npm . . docs/`intro.mdx`/Shapes/`` | namespace | file | 21-51 |
| ``npm . . docs/`intro.mdx`/Shapes/`Drawing a square`/`` | namespace | ``npm . . docs/`intro.mdx`/Shapes/`` | 25-38 |
| ``npm . . docs/`intro.mdx`/Shapes/`Drawing a square`/`Its sides`/`` | namespace | ``npm . . docs/`intro.mdx`/Shapes/`Drawing a square`/`` | 34-38 |
| ``npm . . docs/`intro.mdx`/Shapes/Circles/`` | namespace | ``npm . . docs/`intro.mdx`/Shapes/`` | 40-47 |
| ``npm . . docs/`intro.mdx`/Shapes/`fill and stroke`/`` | namespace | ``npm . . docs/`intro.mdx`/Shapes/`` | 49-51 |

Not parts: `# not a heading` in the fenced block (line 30) and in the expression (line 46), and the
frontmatter's closing `---` (line 3), which no paragraph stands above.

## Uses of `docs/intro.mdx`

Each import line is an import from the file, its path from the file's folder. Each component a
section writes, outside code, whose name an import brought in from such a path, is a use of that
path from the narrowest section holding it. `<Legend />` in the fenced block (line 31) and
`<Chart />` in backticks (line 36) are no uses, nor `<Tip>` (line 43), which no import brought in,
nor `<aside>` in the export (line 18).

| Line | From | Kind | Path |
| --- | --- | --- | --- |
| 10 | file | imports | `../components/Chart.jsx` |
| 11 | file | imports | `Note` |
| 12 | file | imports | `../components/icons` |
| 13 | file | imports | `../data/shapes.json` |
| 23 | ``npm . . docs/`intro.mdx`/Shapes/`` | references | `Note` |
| 27 | ``npm . . docs/`intro.mdx`/Shapes/`Drawing a square`/`` | references | `../components/Chart.jsx` |
| 38 | ``npm . . docs/`intro.mdx`/Shapes/`Drawing a square`/`Its sides`/`` | references | `../components/Chart.jsx` |
| 38 | ``npm . . docs/`intro.mdx`/Shapes/`Drawing a square`/`Its sides`/`` | references | `../components/icons` |

## Nodes of `docs/guide.mdx`

The second `### Example` under `## Use` (line 19) is a duplicate of the first, and `#### Deeper`
under it (line 21) is no part.

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm . . docs/`guide.mdx`/Guide/`` | namespace | file | 6-23 |
| ``npm . . docs/`guide.mdx`/Guide/Install/`` | namespace | ``npm . . docs/`guide.mdx`/Guide/`` | 9-13 |
| ``npm . . docs/`guide.mdx`/Guide/Install/Example/`` | namespace | ``npm . . docs/`guide.mdx`/Guide/Install/`` | 11-13 |
| ``npm . . docs/`guide.mdx`/Guide/Use/`` | namespace | ``npm . . docs/`guide.mdx`/Guide/`` | 15-23 |
| ``npm . . docs/`guide.mdx`/Guide/Use/Example/`` | namespace | ``npm . . docs/`guide.mdx`/Guide/Use/`` | 17-17 |
