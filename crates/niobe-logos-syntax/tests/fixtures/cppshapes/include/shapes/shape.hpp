// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#ifndef SHAPES_SHAPE_HPP
#define SHAPES_SHAPE_HPP

namespace shapes {

// A point on the plane.
struct Point {
    int x;
    int y;
};

/// Something with an area.
class Shape {
public:
    virtual ~Shape() = default;
    virtual double area() const = 0;
    int sides() const;
    static Shape* make(int sides);

    class Builder {
    public:
        Builder& sides(int count);
        Shape* build() const { return make(count_); }

    private:
        int count_ = 0;
    };

protected:
    Shape& operator=(const Shape&) = delete;
};

double scale(double value);
double scale(double value, double by);

template <typename T>
T twice(T value) {
    return value + value;
}

using Area = double;

enum class Kind { Square, Circle };

namespace detail {
int helper();
}

}  // namespace shapes

#endif
