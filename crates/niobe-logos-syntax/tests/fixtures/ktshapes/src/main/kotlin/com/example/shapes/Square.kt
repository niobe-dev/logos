// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes

/** A square, built from its side. */
data class Square(val side: Double) : Shape {
    constructor(side: Int) : this(side.toDouble())

    constructor(text: String) : this(text.toDouble()) {
        require(side >= 0)
    }

    var scale: Int = 1
        get() = field
        set(value) {
            field = value
        }

    init {
        require(side >= 0)
    }

    override fun area(): Double = side * side

    fun grow(by: Double): Square = Square(side + by)

    fun grow(by: Int): Square {
        fun step(x: Double) = x + 1
        class Local
        return Square(step(side) + by)
    }

    fun Double.inUnits(): String = "$this units"

    companion object {
        fun unit() = Square(1.0)
    }

    class Builder {
        fun build() = Square(0.0)
    }

    inner class Corner

    enum class Kind(val weight: Int) {
        SMALL(1) {
            override fun label() = "s"
        },
        LARGE(2);

        open fun label() = "l"
    }
}

class Pair {
    constructor(a: Square)

    constructor(a: Square, b: Square)
}
