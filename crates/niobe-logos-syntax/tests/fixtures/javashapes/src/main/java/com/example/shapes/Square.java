// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes;

import java.util.List;

/**
 * A square.
 */
@SuppressWarnings("unused")
public class Square implements Shape {
    private final double side;
    static final int SIDES = 4;

    public Square(double side) {
        this.side = side;
    }

    Square() {
        this(1);
    }

    @Override
    public double area() {
        return side * side;
    }

    // Twice as wide.
    Square grow() {
        return new Square(side * 2);
    }

    Square grow(double by) {
        return new Square(side + by);
    }

    static double total(List<Shape> shapes) {
        class Sum {
            double value;
        }
        Sum sum = new Sum();
        Runnable each = () -> {
            class Step { }
        };
        Object anonymous = new Object() {
            class Hidden { }
        };
        for (Shape shape : shapes) {
            sum.value += shape.area();
        }
        return sum.value;
    }

    public static class Builder {
        private double side;

        public Builder side(double side) {
            this.side = side;
            return this;
        }

        public Square build() {
            return new Square(side);
        }
    }

    enum Kind {
        SMALL,
        LARGE {
            void label() { }
        };

        void label() { }
    }

    record Pair(int a, int b) {
        Pair {
        }

        Pair(int a) {
            this(a, 0);
        }
    }

    @interface Note {
        String value();
    }
}

class Helper {
    static Square unit() {
        return new Square();
    }
}
