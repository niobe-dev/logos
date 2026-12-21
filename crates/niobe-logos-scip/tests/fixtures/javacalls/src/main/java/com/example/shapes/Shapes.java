// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes;

import java.util.List;

public final class Shapes {
    public static double total(List<Shape> shapes) {
        double sum = 0;
        for (Shape one : shapes) {
            sum += one.area();
        }
        return sum;
    }
}
