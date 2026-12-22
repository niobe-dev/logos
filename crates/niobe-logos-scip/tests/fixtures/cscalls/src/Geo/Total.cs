// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

using System.Collections.Generic;

namespace Geo.Shapes
{
    public static class Total
    {
        public static double Of(IEnumerable<IShape> all)
        {
            double sum = 0;
            foreach (var shape in all)
            {
                sum += shape.Area();
            }
            return sum;
        }

        public static double Doubled(this IShape shape) => shape.Area() * 2;
    }
}
