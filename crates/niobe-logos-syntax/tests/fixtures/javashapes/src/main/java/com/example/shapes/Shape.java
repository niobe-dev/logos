// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes;

/** A shape with an area. */
public interface Shape {
    int SIDES = 0;

    /** Its area. */
    double area();

    default String describe() {
        return "area " + area();
    }
}
