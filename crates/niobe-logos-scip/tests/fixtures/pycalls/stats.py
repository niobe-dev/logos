# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

from geometry import total
from geometry.square import Square


def of_squares(count: int) -> int:
    return total([Square(n) for n in range(count)])
