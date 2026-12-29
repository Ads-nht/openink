package io.github.parthkinkar.openink.canvas

/** When a finger or pen dragging something near the top or bottom of the view scrolls the page (pure, `EdgeScrollTest`). */
object EdgeScroll {
    /** How far from the edge it starts. */
    const val ZONE_DP = 64f
    private const val SLOW_DP = 60f
    private const val FAST_DP = 900f

    /**
     * How fast to scroll, in dp per second: negative towards the top, 0 away from the edges. [y] is
     * the finger, [startY] where it took hold: only moving towards an edge starts it, so grabbing
     * something that already lies there doesn't.
     */
    fun speed(y: Float, startY: Float, top: Float, bottom: Float, zone: Float, slop: Float): Float {
        val down = ((y - (bottom - zone)) / zone).coerceIn(0f, 1f)
        val up = ((top + zone - y) / zone).coerceIn(0f, 1f)
        return when {
            down > 0f && y - startY > slop -> at(down)
            up > 0f && startY - y > slop -> -at(up)
            else -> 0f
        }
    }

    /** Slow at first, faster the closer to the edge. */
    private fun at(depth: Float) = SLOW_DP + (FAST_DP - SLOW_DP) * depth * depth
}
