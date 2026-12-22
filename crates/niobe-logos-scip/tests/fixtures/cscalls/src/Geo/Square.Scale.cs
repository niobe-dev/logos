// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace Geo.Shapes;

public partial class Square
{
    public Square Scale(double by) => new Square(Side * by);

    public Square Scale(int by) => Scale((double)by);
}
