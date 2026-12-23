<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `prismashapes` fixture

Two Prisma schema files small enough to read whole, for `tests/prisma.rs`: a schema with its
datasource and generator, models, an enum and a view, and a second file of a multi-file schema
holding a composite type. Everything below was written by hand from the source, never from the
reader's output, and `tests/prisma.rs` reads these tables and compares the syntax tier against them.
After changing a source file, work the tables out again by reading it.

Every symbol is under the manager `prisma` in the package `.`, with no namespace: a model, a view, a
composite type and an enum are each a type, and each field of a model, a view or a type a term under
it. A name is kept as written. A part's span runs from the comments directly above it, `///`
documentation among them, with no blank line between, to its last line: a block's `}`, or a field's
last line, which an attribute's arguments broken over lines carry on to. Lines are counted from 1,
the copyright header's two lines among them.

Not parts, so each line of theirs belongs to the part around it or to the file: the `datasource`
and `generator` blocks, block attributes (`@@map`, `@@index`), and an enum's values.

## Files

| File |
| --- |
| `schema.prisma` |
| `multi/corner.prisma` |

## Nodes of `schema.prisma`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `prisma . . Drawing#` | type | file | 13-20 |
| `prisma . . Drawing#id.` | function | `prisma . . Drawing#` | 15-15 |
| `prisma . . Drawing#title.` | function | `prisma . . Drawing#` | 16-16 |
| `prisma . . Drawing#shapes.` | function | `prisma . . Drawing#` | 17-17 |
| `prisma . . Shape#` | type | file | 22-32 |
| `prisma . . Shape#id.` | function | `prisma . . Shape#` | 24-24 |
| `prisma . . Shape#label.` | function | `prisma . . Shape#` | 25-25 |
| `prisma . . Shape#fill.` | function | `prisma . . Shape#` | 26-26 |
| `prisma . . Shape#drawing.` | function | `prisma . . Shape#` | 27-28 |
| `prisma . . Shape#drawingId.` | function | `prisma . . Shape#` | 29-29 |
| `prisma . . Fill#` | type | file | 34-37 |
| `prisma . . ShapeCount#` | type | file | 39-42 |
| `prisma . . ShapeCount#drawingId.` | function | `prisma . . ShapeCount#` | 40-40 |
| `prisma . . ShapeCount#shapes.` | function | `prisma . . ShapeCount#` | 41-41 |

## Nodes of `multi/corner.prisma`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `prisma . . Corner#` | type | file | 4-7 |
| `prisma . . Corner#x.` | function | `prisma . . Corner#` | 5-5 |
| `prisma . . Corner#y.` | function | `prisma . . Corner#` | 6-6 |
