// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace Geo.Shapes;

public partial class Square(double side) : IShape
{
    public double Side { get; } = side;

    public double Area() => Side * Side;

    public string Name => "square";
}
