// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import Foundation

/// Anything with an area.
public protocol Shape {
    var name: String { get }

    func area() -> Double

    func scaled(by factor: Double) -> Self
}

public typealias Area = Double

/// The largest of `shapes`.
public func largest(_ shapes: [Shape]) -> Shape? {
    shapes.max { $0.area() < $1.area() }
}

public func largest(of first: Shape, _ second: Shape) -> Shape {
    first.area() >= second.area() ? first : second
}

extension Shape {
    public func describe() -> String {
        "\(name): \(area())"
    }
}

public enum Kind {
    case small, large
    case sized(Int)

    func next() -> Kind {
        switch self {
        case .small: return .large
        default: return .small
        }
    }
}
