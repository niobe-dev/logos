// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

namespace Geo.Shapes;

public interface IShape
{
    double Area();

    string Name { get; }
}
