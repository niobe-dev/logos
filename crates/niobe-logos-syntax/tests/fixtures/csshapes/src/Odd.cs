// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace Odd
{
    interface IWalk { void Walk(); }

    class Many(int size) : IWalk
    {
        static Many() { }
        public Many() : this(1) { }

#if DEBUG
        void Mode() { }
#else
        void Mode(int x) { }
#endif
        int this[string key] { get { return size; } set { } }
        event System.Action Moved { add { } remove { } }
        void IWalk.Walk() { }
        public static bool operator ==(Many a, Many b) => true;
        public static bool operator !=(Many a, Many b) => false;
        public static Many operator -(Many a) => a;
        public static explicit operator int(Many m) => m.size;

        [System.Obsolete]
        // A note between the attribute and the property.
        public int Size { get => size; init { } }
    }

    static class Strings
    {
        extension(string s)
        {
            public int Length2() => s.Length * 2;
            public bool Blank => s.Length == 0;
        }
    }

    class Pair<T> { public void Go() { } }

    class Pair { public void Go() { } }

    partial class Twice { void A() { } }

    partial class Twice { void B() { } }

    namespace Inner.Deeper
    {
        struct Cell { }
    }
}
