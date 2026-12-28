package io.github.parthkinkar.openink.canvas

import kotlin.math.abs

/**
 * Rules of the fast-scroll handle at the edge of a page notebook. A *share* is how far the notebook
 * is scrolled: 0 at its start, 1 at its end. Lengths on the edge are in pixels.
 */
internal object FastScroll {
    /** Shorter notebooks have no handle: a swipe is enough there. */
    const val MIN_PAGES = 5
    /** A drag over fewer pages than this leaves no "Back to p. N". */
    const val FAR = 3

    /** Where the handle's top is on an edge of length [track]. */
    fun handleTop(share: Float, track: Float, handle: Float): Float = share.coerceIn(0f, 1f) * (track - handle).coerceAtLeast(0f)

    /** The share for a finger at [y] on the edge that took hold of the handle [grip] below its top. */
    fun shareAt(y: Float, grip: Float, track: Float, handle: Float): Float {
        val room = track - handle
        return if (room <= 0f) 0f else ((y - grip) / room).coerceIn(0f, 1f)
    }

    /** What a drag from page [from] to page [to] does with the way back. */
    enum class WayBack { NEW, KEEP, DROP, NONE }

    /**
     * Several drags in a row are one search: the first place stays the one to go back to. [origin]
     * and [lastEnd] are the pages of the way back an earlier drag left (null: none is showing).
     */
    fun wayBack(from: Int, to: Int, origin: Int?, lastEnd: Int?): WayBack = when {
        origin != null && lastEnd != null && abs(from - lastEnd) < FAR -> if (abs(to - origin) < FAR) WayBack.DROP else WayBack.KEEP
        abs(to - from) >= FAR -> WayBack.NEW
        else -> WayBack.NONE
    }
}
