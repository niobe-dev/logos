// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#include "shapes/shape.hpp"

#include <vector>

namespace shapes {

class Square : public Shape {
public:
    explicit Square(double side) : side_(side) {}
    double area() const override { return scale(side_ * side_); }
    bool operator==(const Square& other) const;

private:
    double side_;
};

bool Square::operator==(const Square& other) const {
    return side_ == other.side_;
}

int Shape::sides() const { return 4; }

Shape* Shape::make(int sides) {
    (void)sides;
    return new Square(1);
}

Shape::Builder& Shape::Builder::sides(int count) {
    count_ = count;
    return *this;
}

double scale(double value) { return value * detail::helper(); }

double scale(double value, double by) { return value * by; }

namespace detail {
int helper() { return twice(1); }
}  // namespace detail

template <typename T>
class Box {
public:
    explicit Box(T value);
    T get() const { return value_; }

private:
    T value_;
};

template <typename T>
Box<T>::Box(T value) : value_(value) {}

template <>
class Box<char> {
public:
    int special() const { return 1; }
};

}  // namespace shapes

namespace {
int hidden() { return 3; }
}  // namespace

static int counted(const std::vector<int>& values) { return static_cast<int>(values.size()); }

int main() {
    std::vector<int> values{hidden()};
    shapes::Shape* shape = shapes::Shape::make(4);
    return static_cast<int>(shape->area()) + counted(values);
}
