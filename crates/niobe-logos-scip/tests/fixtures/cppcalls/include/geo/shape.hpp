// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#ifndef GEO_SHAPE_HPP
#define GEO_SHAPE_HPP

namespace geo {

class Shape {
public:
    virtual ~Shape() = default;
    virtual int area() const = 0;
};

int total(const Shape* const* all, int count);

}  // namespace geo

#endif
