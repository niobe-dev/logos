<?php
// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

if (!function_exists('area_of')) {
    // Guarded, as a package's helpers are.
    function area_of(float $side): float
    {
        return $side * $side;
    }
}

function outer(): callable
{
    function inner(): void
    {
    }

    return fn () => 1;
}
