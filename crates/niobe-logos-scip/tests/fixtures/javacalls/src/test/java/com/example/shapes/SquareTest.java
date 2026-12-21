// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class SquareTest {
    @Test
    public void area() {
        assertEquals(4.0, Square.of(2).area(), 0.0);
        assertEquals(2, Unit.values().length);
    }
}
