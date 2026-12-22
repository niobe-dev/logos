// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

using Geo.Shapes;

namespace App;

public static class Program
{
    public static int Main()
    {
        var square = new Square(2).Scale(3);
        var report = new Report();
        report.Add(square);
        var box = new Box<Square>(square);
        return (int)Total.Of([box.Value]) + report.First().Length;
    }
}

public class Box<T>(T value)
{
    public T Value { get; } = value;
}
