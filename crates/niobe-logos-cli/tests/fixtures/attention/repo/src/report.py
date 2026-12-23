# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

from shapes import area


def report(width, height):
    return f"area {area(width, height)}"
