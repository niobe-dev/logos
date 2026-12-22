// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes

import kotlin.math.max

/** A shape with an area. */
interface Shape {
    fun area(): Double

    fun describe(): String = "area ${area()}"
}

typealias Area = Double

// The larger of two shapes' areas.
fun largest(a: Shape, b: Shape): Area = max(a.area(), b.area())

fun largest(shapes: List<Shape>): Area = shapes.maxOf { it.area() }

fun Shape.doubled(): Area = area() * 2

private fun List<Shape>.total(): Area = sumOf { it.area() }

val UNIT: Area = 1.0

object Registry {
    private val known = mutableListOf<Shape>()

    fun add(shape: Shape) {
        known += shape
    }

    fun count() = known.size
}
