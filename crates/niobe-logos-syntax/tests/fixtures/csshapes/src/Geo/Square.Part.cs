// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace Geo.Shapes;

public partial class Square
{
    public double Perimeter() => Side * 4;
    partial void Changed();
}

file class Secret
{
    internal int Value() => 1;
}
