// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#ifndef GEO_SQUARE_HPP
#define GEO_SQUARE_HPP

#include "shape.hpp"

namespace geo {

class Square : public Shape {
public:
    explicit Square(int side);
    int area() const override;
    int side() const { return side_; }

private:
    int side_;
};

}  // namespace geo

#endif
