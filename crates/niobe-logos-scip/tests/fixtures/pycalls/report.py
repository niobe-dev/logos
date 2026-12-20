# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

import geometry.shape as shapes
from geometry import Square


def build() -> Square:
    return Square(2)


def describe(square: Square) -> int:
    return square.area()


def named() -> shapes.Shape:
    return build()
