# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

import sys

if sys.version_info >= (3, 8):

    def guarded():
        pass

try:
    import json
except ImportError:

    def fallback():
        pass


def outer():
    class Local:
        def method(self):
            pass

    return Local
