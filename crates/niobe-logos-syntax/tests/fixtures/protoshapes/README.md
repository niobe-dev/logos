<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `protoshapes` fixture

Three Protocol Buffers schemas small enough to read whole, for `tests/proto.rs`. Everything below
was written by hand from the source, never from the parser's output, and `tests/proto.rs` reads
these tables and compares the syntax tier against them. After changing a source file, work the
tables out again by reading it. `protoc` compiles the three as they stand.

Every symbol is under the manager `protobuf` in the package `.`, below a namespace for each name of
the file's `package` statement, `acme.shapes.v1` being `acme/shapes/v1/`, and none where it has
none. A message and an enum are each a type, named under the message they are written in; a service
is a type and each RPC a method under it, with `()`. A node's span runs from the comments directly
above it, with no blank line between, to its last line. Lines are counted from 1, the copyright
header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: the `syntax`, `package`, `import`
and `option` statements, fields, `oneof`s, enum values, a proto2 `group` and its fields,
`extensions` ranges, `extend` blocks, and an RPC's options.

## Files

| File |
| --- |
| `acme/shapes/v1/shapes.proto` |
| `acme/common/units.proto` |
| `legacy/old.proto` |

## Nodes of `acme/shapes/v1/shapes.proto`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `protobuf . . acme/shapes/v1/Shape#` | type | file | 10-31 |
| `protobuf . . acme/shapes/v1/Shape#Corner#` | type | `protobuf . . acme/shapes/v1/Shape#` | 18-22 |
| `protobuf . . acme/shapes/v1/Shape#Fill#` | type | `protobuf . . acme/shapes/v1/Shape#` | 24-27 |
| `protobuf . . acme/shapes/v1/Square#` | type | file | 33-33 |
| `protobuf . . acme/shapes/v1/Circle#` | type | file | 35-35 |
| `protobuf . . acme/shapes/v1/AreaReply#` | type | file | 37-40 |
| `protobuf . . acme/shapes/v1/Shapes#` | type | file | 42-50 |
| `protobuf . . acme/shapes/v1/Shapes#Area().` | function | `protobuf . . acme/shapes/v1/Shapes#` | 44-45 |
| `protobuf . . acme/shapes/v1/Shapes#Watch().` | function | `protobuf . . acme/shapes/v1/Shapes#` | 47-49 |

## Nodes of `acme/common/units.proto`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `protobuf . . acme/common/Unit#` | type | file | 10-13 |
| `protobuf . . acme/common/Measure#` | type | file | 15-22 |
| `protobuf . . acme/common/Measure#Range#` | type | `protobuf . . acme/common/Measure#` | 16-19 |

## Nodes of `legacy/old.proto`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `protobuf . . Old#` | type | file | 8-13 |
| `protobuf . . Legacy#` | type | file | 23-23 |

## Lines of `acme/shapes/v1/shapes.proto`

| Lines | Node | Why |
| --- | --- | --- |
| 6-6 | file | the `package` statement |
| 14-14 | `protobuf . . acme/shapes/v1/Shape#` | a field of a `oneof` |
| 20-20 | `protobuf . . acme/shapes/v1/Shape#Corner#` | a nested message's field |
| 48-48 | `protobuf . . acme/shapes/v1/Shapes#Watch().` | an RPC's option |

## Lines of `legacy/old.proto`

| Lines | Node | Why |
| --- | --- | --- |
| 10-10 | `protobuf . . Old#` | a `group`'s field |
| 16-16 | file | an `extend` block |
