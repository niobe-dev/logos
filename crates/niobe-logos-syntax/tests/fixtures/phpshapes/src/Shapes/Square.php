<?php
// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace App\Shapes;

#[\Attribute]
final class Square implements Shape
{
    use Named;

    public const SIDES = 4;

    private static int $made = 0;

    public function __construct(private float $side = 1.0)
    {
        self::$made++;
    }

    // The area, in square units.
    public function area(): float
    {
        return $this->side * $this->side;
    }

    public static function named(string $name): static
    {
        return new static(strlen($name));
    }

    private function check(): void
    {
        $grow = function (float $by) {
            return $this->side + $by;
        };
        $shape = new class {
            public function inner(): void {}
        };
    }

    public function jsonSerialize(): mixed
    {
        return ['side' => $this->side];
    }
}

abstract class Polygon
{
    abstract protected function corners(): int;
}
