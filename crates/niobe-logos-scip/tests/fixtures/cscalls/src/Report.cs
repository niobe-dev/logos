// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

using System.Collections.Generic;
using Geo.Shapes;
using Rows.Kinds;

namespace Rows.Kinds
{
    public record Line(string Name, double Area);
}

public class Report
{
    private readonly List<Line> lines = new();

    public Line this[int at] => lines[at];

    public void Add(IShape shape) => lines.Add(new Line(shape.Name, shape.Doubled()));

    public string First() => this[0].Name;
}
