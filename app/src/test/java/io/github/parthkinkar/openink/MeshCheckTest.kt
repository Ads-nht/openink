package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.MeshCheck
import org.junit.Assert.assertEquals
import org.junit.Test

/** Finding ink where no ink belongs. */
class MeshCheckTest {
    private val w = 40
    private val h = 30
    private val black = 0xFF000000.toInt()

    private fun page(vararg ink: Pair<IntRange, IntRange>) = IntArray(w * h) { i ->
        if (ink.any { (xs, ys) -> i % w in xs && i / w in ys }) black else -1
    }

    @Test fun sameInkHasNoStrays() = assertEquals(0, stray(page(5..35 to 5..7), page(5..35 to 5..7)))

    @Test fun edgesMayDifferALittle() = assertEquals(0, stray(page(3..37 to 3..9), page(5..35 to 5..7)))

    /** A spike down from the line: everything more than 3 pixels below it counts. */
    @Test fun aSpikeCounts() = assertEquals(2 * 15, stray(page(5..35 to 5..7, 20..21 to 8..25), page(5..35 to 5..7)))

    @Test fun missingInkIsNotStray() = assertEquals(0, stray(page(), page(5..35 to 5..7)))

    private fun stray(drawn: IntArray, expected: IntArray) = MeshCheck.strayPixels(drawn, expected, w, h, 3)
}
