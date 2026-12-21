// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.report;

import com.example.shapes.Shapes;
import com.example.shapes.Square;
import java.util.List;

public class Report {
    static String describe(Square square) {
        return "side " + square.side + ", area " + square.area();
    }

    public static String named(double side) {
        Square square = Square.of(side);
        return describe(square) + " of " + Shapes.total(List.of(square, new Square(side)));
    }
}
