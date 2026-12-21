// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.app;

import com.example.shapes.Shape;
import com.example.shapes.ShapeKt;
import com.example.shapes.Square;
import java.util.List;

public final class App {
    public static void main(String[] args) {
        Square square = new Square(2.0);
        Shape biggest = ShapeKt.largest(List.of(square));
        System.out.println(square.inUnits() + " " + biggest.area() + " " + Units.label(1.0));
    }
}
