package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.EdgeScroll
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class EdgeScrollTest {
    private fun speed(y: Float, start: Float = 500f) = EdgeScroll.speed(y, start, top = 100f, bottom = 1000f, zone = 100f, slop = 8f)

    @Test fun nothingAwayFromTheEdges() {
        assertEquals(0f, speed(300f), 0f)
        assertEquals(0f, speed(899f), 0f)
    }

    @Test fun fasterTowardsTheEdgeAndBeyond() {
        assertTrue(speed(920f) > 0f)
        assertTrue(speed(980f) > speed(920f))
        assertEquals(speed(1000f), speed(1200f), 0f)
        assertEquals(-speed(980f), speed(120f), 0.01f)
    }

    @Test fun takingHoldNearAnEdgeDoesNotScroll() {
        assertEquals(0f, speed(950f, start = 950f), 0f)
        assertEquals(0f, speed(940f, start = 950f), 0f) // away from the edge
        assertTrue(speed(970f, start = 950f) > 0f)
        assertEquals(0f, speed(150f, start = 145f), 0f)
    }
}
