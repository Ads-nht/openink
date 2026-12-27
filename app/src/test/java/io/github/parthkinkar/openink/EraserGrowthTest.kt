package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.EraserGrowth
import io.github.parthkinkar.openink.canvas.EraserSize
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class EraserGrowthTest {
    private val medium = EraserSize.MEDIUM.radiusDp
    private var now = 0L

    private fun started() = EraserGrowth().also { now = 1000; it.start(medium, now) }

    /** Moves at [speed] dp/s for [ms], one sample every [step] ms. */
    private fun EraserGrowth.go(speed: Float, ms: Int, step: Int = 8): Float {
        repeat(ms / step) { now += step; move(speed * step / 1000f, now) }
        return radius
    }

    @Test fun slowErasingKeepsTheChosenSize() {
        for (size in EraserSize.entries) {
            val g = EraserGrowth().also { now = 0; it.start(size.radiusDp, 0) }
            assertEquals(size.radiusDp, g.go(400f, 2000), 0.01f)
        }
    }

    @Test fun growsWithSpeedUpToTheLargest() {
        val fast = started().go(1000f, 1500)
        val faster = started().go(1600f, 1500)
        assertTrue(fast > medium + 5 && faster > fast + 5)
        assertEquals(EraserGrowth.MAX_RADIUS, started().go(6000f, 1500), 0.5f)
    }

    @Test fun aShortFlickBarelyGrows() {
        assertTrue(started().go(1500f, 60) < medium * 1.6f)
    }

    @Test fun fullSizeAfterAboutHalfASecond() {
        assertTrue(started().go(3000f, 500) > EraserGrowth.MAX_RADIUS * 0.9f)
    }

    @Test fun smallAgainSoonAfterSlowingDown() {
        val g = started()
        g.go(3000f, 1000)
        assertTrue(g.go(150f, 400) < medium * 1.15f)
    }

    @Test fun turnsWhileRubbingDontShrinkIt() {
        val g = started()
        g.go(2500f, 800)
        val before = g.radius
        g.go(100f, 40) // the pen turns round
        assertTrue(g.radius > before * 0.97f)
    }

    @Test fun afterARestTheNextMoveIsSmall() {
        val g = started()
        g.go(3000f, 1000)
        now += 600
        assertEquals(medium, g.move(2f, now), 0.5f)
    }

    @Test fun sameAtAnySampleRate() {
        assertEquals(started().go(1500f, 600, step = 4), started().go(1500f, 600, step = 12), 1.5f)
    }

    @Test fun samplesWithTheSameTimeCountTogether() {
        val g = started()
        val h = started()
        now = 1000
        repeat(60) { now += 8; g.move(6f, now); g.move(6f, now); h.move(0f, now - 4); h.move(12f, now) }
        assertTrue(g.radius > medium && h.radius > medium)
    }

    @Test fun everySwipeStartsSmall() {
        val g = started()
        g.go(3000f, 1000)
        g.start(medium, now)
        assertEquals(medium, g.radius, 0f)
    }
}
