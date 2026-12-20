# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

from .shape import Shape


class Square(Shape):
    def __init__(self, side: int) -> None:
        self.side = side

    def area(self) -> int:
        return self.side * self.side

    def sides(self) -> int:
        return 4
