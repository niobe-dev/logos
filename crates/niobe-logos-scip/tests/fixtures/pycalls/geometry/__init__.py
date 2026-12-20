# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

"""Shapes, and their area summed."""

from .shape import Shape
from .square import Square


def total(shapes: list[Shape]) -> int:
    return sum(one.area() for one in shapes)


__all__ = ["Shape", "Square", "total"]
