# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

"""Shapes, measured."""

from .read import header

UNIT = 1
_cache = {}


def area(w, h):
    """The area of a rectangle."""
    return w * h


def _hidden():
    return area(1, 2)
