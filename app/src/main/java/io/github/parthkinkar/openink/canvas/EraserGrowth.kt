package io.github.parthkinkar.openink.canvas

import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min

/**
 * The size of an eraser that grows while the pen moves fast and goes back to the chosen size when
 * it slows down. Pure rules in screen dp and milliseconds, so it feels the same at any zoom.
 *
 * Quick back-and-forth rubbing counts as fast: the length of the path matters, not its direction.
 * The short dips in speed at each turn don't shrink the eraser ([HOLD_MS]).
 */
class EraserGrowth {
    var radius = 0f
        private set
    private var base = 0f
    private var speed = 0f // dp per second, smoothed
    private var lastMs = 0L
    private var pending = 0f // distance of samples with the same time stamp
    private var slowMs = 0f // how long the eraser has been bigger than the speed asks for

    /** The pen touches the page: every swipe starts with the chosen size. */
    fun start(baseRadius: Float, timeMs: Long) {
        base = baseRadius
        radius = baseRadius
        speed = 0f
        lastMs = timeMs
        pending = 0f
        slowMs = 0f
    }

    /** The pen moved [distance] dp since the last call. Returns the new [radius]. */
    fun move(distance: Float, timeMs: Long): Float {
        pending += distance
        val dt = (timeMs - lastMs).toFloat()
        if (dt <= 0f) return radius
        lastMs = timeMs
        speed += (pending / dt * 1000f - speed) * share(dt, SPEED_MS)
        pending = 0f
        val target = target(base, speed)
        if (target >= radius) {
            slowMs = 0f
            radius += (target - radius) * share(dt, GROW_MS)
        } else {
            val before = slowMs
            slowMs += dt
            val shrinking = slowMs - max(before, HOLD_MS)
            if (shrinking > 0f) radius += (target - radius) * share(shrinking, SHRINK_MS)
        }
        return radius
    }

    companion object {
        /** Up to this speed (dp per second) the eraser keeps the chosen size. */
        const val START_SPEED = 470f
        /** How much the radius grows (dp) per dp/s above [START_SPEED]. */
        const val GROWTH = 0.025f
        const val MAX_RADIUS = 52f
        private const val SPEED_MS = 50f
        private const val GROW_MS = 150f
        private const val HOLD_MS = 100f
        private const val SHRINK_MS = 45f

        /** The radius a steady [speed] leads to. */
        fun target(base: Float, speed: Float): Float =
            max(base, min(MAX_RADIUS, base + max(0f, speed - START_SPEED) * GROWTH))

        /** The part of the way covered after [dt] ms when following a value with time constant [tau]. */
        private fun share(dt: Float, tau: Float) = 1f - exp(-dt / tau)
    }
}
