// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import Foundation

public final class Square: Shape {
    public private(set) var side: Double
    public let name = "square"

    public init(side: Double) {
        self.side = side
    }

    convenience init() {
        self.init(side: 1)
    }

    deinit {
        print("gone")
    }

    // The area, worked out each time.
    public func area() -> Double {
        side * side
    }

    public func scaled(by factor: Double) -> Square {
        Square(side: side * factor)
    }

    @discardableResult
    func move(to x: Double, by step: Double) -> Double {
        let moved = x + step
        func local() {}
        return moved
    }

    public subscript(index: Int) -> Double {
        index == 0 ? side : 0
    }

    private func bump() { side += 1 }; func `default`() {}

    struct Corner {
        let x: Double
    }

    enum Edge: Int {
        case top = 1, bottom
    }
}

extension Square.Corner {
    func distance(to other: Square.Corner) -> Double {
        abs(other.x - x)
    }
}

public actor Counter {
    var count = 0

    func add(_ n: Int) {
        count += n
    }
}
