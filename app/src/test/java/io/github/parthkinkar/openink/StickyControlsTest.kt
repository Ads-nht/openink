package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.StickyFold
import io.github.parthkinkar.openink.model.LinkBox
import io.github.parthkinkar.openink.model.PassageLink
import io.github.parthkinkar.openink.model.StickyElement
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class StickyControlsTest {
    private val linked = PassageLink("passage-page", listOf(LinkBox(3f, 4f, 30f, 12f)), "A passage", 7)
    private fun note() = StickyElement("note", 200f, 300f, 180f, 220f, 0f, "Original text", 16f,
        0xFF172134.toInt(), 0xFFFDE9A0.toInt(), bold = true, baseHeight = 180f, link = linked)

    @Test fun tapSlopIsInclusiveAndDragDoesNotTurnBackIntoTap() {
        assertFalse(StickyFold.isDrag(false, 3f, 4f, 5f))
        assertTrue(StickyFold.isDrag(false, 3.1f, 4f, 5f))
        assertTrue(StickyFold.isDrag(true, 0f, 0f, 5f))
    }

    @Test fun foldAndDeleteAreSeparateAndHaveADeadGap() {
        val e = note()
        // Default 180-point note: 13.5-point buttons; fold and delete differ by 1.6 sizes.
        val y = e.cy - e.height / 2 + 13.5f * .7f
        val right = e.cx + e.width / 2
        assertEquals(StickyFold.Control.FOLD, StickyFold.hit(e, right - 13.5f * .7f, y, 0f, true))
        assertEquals(StickyFold.Control.DELETE, StickyFold.hit(e, right - 13.5f * 2.3f, y, 0f, true))
        assertEquals(StickyFold.Control.FOLD, StickyFold.hit(e, right - 13.5f * .7f, y, 15f, true))
        assertNull(StickyFold.hit(e, right - 13.5f * 1.55f, y, 15f, true))
        assertNull(StickyFold.hit(e, right - 13.5f * 2.3f, y, 0f, false)) // view-only
        assertNull(StickyFold.hit(e, e.cx, e.cy, 3f, true))
    }

    @Test fun tinyNotesOnlyHaveFoldAndFoldedNotesOnlyHaveMarker() {
        val small = note().copy(width = 60f, height = 50f)
        assertFalse(StickyFold.hasDelete(small))
        val right = small.cx + small.width / 2
        val y = small.cy - small.height / 2 + 9f * .7f
        assertEquals(StickyFold.Control.FOLD, StickyFold.hit(small, right - 9f * .7f, y, 0f, true))
        assertNull(StickyFold.hit(small, right - 9f * 2.3f, y, 0f, true))
        val marker = note().fold()
        assertFalse(StickyFold.hasDelete(marker))
        assertEquals(StickyFold.Control.MARKER, StickyFold.hit(marker, marker.cx, marker.cy, 0f, true))
    }

    @Test fun rotatedControlsFollowTheNote() {
        val e = note().copy(rotation = 90f)
        val x = e.width / 2 - 13.5f * 2.3f
        val y = -e.height / 2 + 13.5f * .7f
        // Rotate the local delete target by +90 degrees.
        assertEquals(StickyFold.Control.DELETE, StickyFold.hit(e, e.cx - y, e.cy + x, 0f, true))
    }

    @Test fun movedMarkerKeepsLinkTextStyleSizeAndOpensAtNewLocation() {
        val original = note().fold()
        val moved = StickyFold.movedMarker(original, 44f, -31f, null, null)
        assertEquals(original.copy(cx = original.cx + 44f, cy = original.cy - 31f), moved)
        assertSame(linked, moved.link)
        assertTrue(moved.folded)
        val opened = moved.opened()
        assertFalse(opened.folded)
        assertEquals(note().width, opened.width, 0.001f)
        assertEquals(note().height, opened.height, 0.001f)
        assertEquals(44f, opened.cx - note().cx, 0.01f)
        assertEquals(-31f, opened.cy - note().cy, 0.01f)
        assertEquals(linked, opened.link)
    }

    @Test fun markerClampsAtAllPageEdgesEvenWhenRotated() {
        val marker = note().copy(rotation = 45f).fold()
        val extent = marker.width / kotlin.math.sqrt(2f)
        val topLeft = StickyFold.movedMarker(marker, -10000f, -10000f, 400f, 500f)
        assertEquals(extent, topLeft.cx, 0.001f)
        assertEquals(extent, topLeft.cy, 0.001f)
        val bottomRight = StickyFold.movedMarker(marker, 10000f, 10000f, 400f, 500f)
        assertEquals(400f - extent, bottomRight.cx, 0.001f)
        assertEquals(500f - extent, bottomRight.cy, 0.001f)
        assertEquals(marker.copy(cx = bottomRight.cx, cy = bottomRight.cy), bottomRight)
        assertEquals(linked, bottomRight.link)
        // Infinite canvas deliberately has no paper edge.
        assertTrue(StickyFold.movedMarker(marker, -10000f, 10000f, null, null).cx < 0f)
    }
}
