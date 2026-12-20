# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko


class Shape:
    def area(self) -> int:
        raise NotImplementedError

    def sides(self) -> int:
        return 0
