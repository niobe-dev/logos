<?php
// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace Acme\Util {
    class Text
    {
        public function upper(string $s): string
        {
            return strtoupper($s);
        }
    }
}

namespace {
    function legacy_helper(): void
    {
    }
}
