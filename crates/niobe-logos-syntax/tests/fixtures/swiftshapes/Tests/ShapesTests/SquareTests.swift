// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import XCTest
@testable import Shapes

final class SquareTests: XCTestCase {
    func testArea() {
        XCTAssertEqual(Square(side: 2).area(), 4)
    }
}
