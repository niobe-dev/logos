<?php
// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

declare(strict_types=1);

namespace App\Shapes;

use JsonSerializable;

/**
 * Anything with an area.
 */
interface Shape extends JsonSerializable
{
    public const UNIT = 'cm';

    public function area(): float;

    public static function named(string $name): static;
}

/** Gives a shape a name. */
trait Named
{
    private string $name = '';

    public function name(): string
    {
        return $this->name;
    }
}

enum Color: string
{
    case Red = 'red';
    case Blue = 'blue';

    public function label(): string
    {
        return ucfirst($this->value);
    }
}
