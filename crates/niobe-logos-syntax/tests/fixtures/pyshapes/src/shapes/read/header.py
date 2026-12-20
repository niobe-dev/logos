# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

import functools


# A header, as it is read.
class Header:
    """A header."""

    size = 4

    def read(self, data):
        return parse(data)

    @property
    def width(self):
        return self.size

    @width.setter
    def width(self, value):
        self.size = value

    class Inner:
        def deep(self):
            pass


def parse(data):
    def helper():
        return 1

    return helper() + len(data)


@functools.lru_cache(maxsize=None)
def cached(key):
    return key


async def fetch():
    pass
