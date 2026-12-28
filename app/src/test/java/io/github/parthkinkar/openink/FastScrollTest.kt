package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.FastScroll
import io.github.parthkinkar.openink.canvas.FastScroll.WayBack
import org.junit.Assert.assertEquals
import org.junit.Test

class FastScrollTest {
    @Test fun theHandleReachesBothEnds() {
        assertEquals(0f, FastScroll.handleTop(0f, 1000f, 100f), 0f)
        assertEquals(900f, FastScroll.handleTop(1f, 1000f, 100f), 0f)
        assertEquals(900f, FastScroll.handleTop(1.4f, 1000f, 100f), 0f)
        assertEquals(0f, FastScroll.handleTop(0.5f, 80f, 100f), 0f)
    }

    @Test fun takingHoldDoesNotMoveThePages() {
        for (share in listOf(0f, 0.3f, 1f)) for (grip in listOf(0f, 40f, 100f)) {
            val y = FastScroll.handleTop(share, 1000f, 100f) + grip
            assertEquals(share, FastScroll.shareAt(y, grip, 1000f, 100f), 0.0001f)
        }
    }

    @Test fun draggingPastTheEndsStops() {
        assertEquals(0f, FastScroll.shareAt(-300f, 20f, 1000f, 100f), 0f)
        assertEquals(1f, FastScroll.shareAt(5000f, 20f, 1000f, 100f), 0f)
        assertEquals(0f, FastScroll.shareAt(50f, 20f, 100f, 100f), 0f)
    }

    @Test fun onlyALongDragLeavesAWayBack() {
        assertEquals(WayBack.NONE, FastScroll.wayBack(10, 12, null, null))
        assertEquals(WayBack.NEW, FastScroll.wayBack(10, 13, null, null))
        assertEquals(WayBack.NEW, FastScroll.wayBack(200, 4, null, null))
    }

    @Test fun severalDragsInARowKeepTheFirstPlace() {
        assertEquals(WayBack.KEEP, FastScroll.wayBack(212, 230, origin = 10, lastEnd = 211))
        assertEquals(WayBack.KEEP, FastScroll.wayBack(212, 213, origin = 10, lastEnd = 212))
        // Read on elsewhere in between: that's a new place to go back to.
        assertEquals(WayBack.NEW, FastScroll.wayBack(240, 300, origin = 10, lastEnd = 212))
        assertEquals(WayBack.NONE, FastScroll.wayBack(240, 241, origin = 10, lastEnd = 212))
    }

    @Test fun draggedBackToTheStartNeedsNoWayBack() {
        assertEquals(WayBack.DROP, FastScroll.wayBack(212, 11, origin = 10, lastEnd = 212))
    }
}
