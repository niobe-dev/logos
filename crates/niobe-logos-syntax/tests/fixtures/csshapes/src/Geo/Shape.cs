// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

using System;
using System.Collections.Generic;

namespace Geo.Shapes
{
    /// <summary>A shape.</summary>
    public interface IShape
    {
        double Area();
        string Name { get; }
        event EventHandler Changed;
    }

    public abstract class Shape : IShape
    {
        protected Shape() { }
        protected Shape(string name) { this.name = name; }
        ~Shape() { }

        private readonly string name = "";
        public string Name => name;
        public int Sides { get; set; }
        public double this[int index] => index;
        public event EventHandler Changed;
        public const int Max = 3;

        public abstract double Area();
        public virtual string Describe() => Name + Area();
        public string Describe(int digits) => Math.Round(Area(), digits).ToString();
        public string Describe<T>(T extra) => Describe() + extra;

        public static Shape operator +(Shape a, Shape b) => a;
        public static implicit operator double(Shape s) => s.Area();

        public class Nested
        {
            public void Inner() { }
        }

        protected void Raise()
        {
            Changed?.Invoke(this, EventArgs.Empty);
            int Local(int x) => x + 1;
            Local(2);
        }
    }

    public enum Mode { Low, High }

    public struct Point
    {
        public double X, Y;
        public Point(double x, double y) { X = x; Y = y; }
    }

    public record Size(double Width, double Height)
    {
        public double Area() => Width * Height;
    }

    public record struct Pair(int A, int B);

    public delegate double Measure(Shape s);

    public partial class Square : Shape
    {
        public Square(double side) { Side = side; }
        public double Side { get; }
        public override double Area() => Side * Side;
    }

    public static class Extensions
    {
        public static double Twice(this Shape s) => s.Area() * 2;
        public static List<T> Listed<T>(T one) where T : Shape => new List<T> { one };
    }
}

namespace Geo.Shapes.More
{
    class Hidden { void Nothing() { } }
}
