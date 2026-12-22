// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

using Geo.Shapes;
using static System.Math;

var square = new Square(2);
Console.WriteLine(square.Area() + square.Twice() + Abs(-1));
Helper.Run(square);

static class Helper
{
    public static void Run(Shape s)
    {
        Measure m = x => x.Area();
        System.Console.WriteLine(m(s) + s.Describe(2) + new Size(1, 2).Area());
        var p = new Point(1, 2);
        Mode mode = Mode.High;
    }
}

class Generic<T> where T : new()
{
    public T Make() => new T();
    class Inner<U> { public U Get() => default!; }
}
