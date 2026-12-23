# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

"""Writes the two SCIP indexes of this fixture, as an indexer of Lua would.

No published indexer writes SCIP for Lua, so these are written here, by
the protocol's field numbers, from where each name is written in
`geo/shapes.lua` and `report.lua`: each occurrence's range is found by
searching the line for the name, so the script and the sources cannot
disagree. `index.scip` names every part as the description in the README
does; `index-by-place.scip` names them the indexer's own way, in another
package. Run it from this directory with `python3 make_index.py`.
"""

import sys

DEFINITION = 1


def varint(value):
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def field(number, wire, payload):
    key = varint(number << 3 | wire)
    if wire == 0:
        return key + varint(payload)
    return key + varint(len(payload)) + payload


def text(number, value):
    return field(number, 2, value.encode())


def occurrence(path, line, name, symbol, role, nth=0):
    """The occurrence of `name` on 1-based `line` of `path`, its `nth`."""
    written = open(path, encoding="utf-8").read().splitlines()[line - 1]
    start = -1
    for _ in range(nth + 1):
        start = written.index(name, start + 1)
    span = b"".join(varint(n) for n in (line - 1, start, start + len(name)))
    body = field(1, 2, span) + text(2, symbol)
    if role:
        body += field(3, 0, role)
    return field(2, 2, body)


def document(path, occurrences):
    return field(2, 2, text(1, path) + text(4, "lua") + b"".join(occurrences))


def index(name, area, perimeter, summary, twice):
    tool = text(1, "scip-lua") + text(2, "0.0.0-fixture")
    metadata = field(2, 2, tool) + text(3, "file:///fixture/") + field(4, 0, 1)
    shapes = document(
        "geo/shapes.lua",
        [
            occurrence("geo/shapes.lua", 7, "M.area", area, DEFINITION),
            occurrence("geo/shapes.lua", 11, "M.perimeter", perimeter, DEFINITION),
        ],
    )
    report = document(
        "report.lua",
        [
            occurrence("report.lua", 6, "summary", summary, DEFINITION),
            occurrence("report.lua", 7, "area", area, 0),
            occurrence("report.lua", 7, "perimeter", perimeter, 0),
            occurrence("report.lua", 10, "twice", twice, DEFINITION),
            occurrence("report.lua", 11, "summary", summary, 0),
        ],
    )
    with open(name, "wb") as out:
        out.write(field(1, 2, metadata) + shapes + report)


def main():
    named = "scip-lua . repo . "
    index(
        "index.scip",
        named + "`geo/shapes`/`M.area`().",
        named + "`geo/shapes`/`M.perimeter`().",
        named + "report/summary().",
        named + "report/twice().",
    )
    own = "scip-lua luarocks shapes 1.0 "
    index(
        "index-by-place.scip",
        own + "area().",
        own + "perimeter().",
        own + "summary().",
        own + "twice().",
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
