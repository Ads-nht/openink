package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.StickyFold
import io.github.parthkinkar.openink.canvas.StickyMeasure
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

    @Test fun anOpenNoteHasOnlyTheFoldButton() {
        val e = note()
        val y = e.cy - e.height / 2 + 13.5f * .7f
        val right = e.cx + e.width / 2
        assertEquals(StickyFold.Control.FOLD, StickyFold.hit(e, right - 13.5f * .7f, y, 0f))
        assertNull(StickyFold.hit(e, right - 13.5f * 2.3f, y, 8f))
        assertNull(StickyFold.hit(e, e.cx, e.cy, 3f))
        val marker = e.fold()
        assertEquals(StickyFold.Control.MARKER, StickyFold.hit(marker, marker.cx, marker.cy, 0f))
    }

    @Test fun theFoldButtonFollowsATurnedNote() {
        val e = note().copy(rotation = 90f)
        val x = e.width / 2 - 13.5f * .7f
        val y = -e.height / 2 + 13.5f * .7f
        assertEquals(StickyFold.Control.FOLD, StickyFold.hit(e, e.cx - y, e.cy + x, 0f))
    }

    @Test fun movingKeepsLinkTextStyleSizeAndOpensAtNewLocation() {
        val original = note().fold()
        val moved = StickyFold.moved(original, 44f, -31f, null, null)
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
        val topLeft = StickyFold.moved(marker, -10000f, -10000f, 400f, 500f)
        assertEquals(extent, topLeft.cx, 0.001f)
        assertEquals(extent, topLeft.cy, 0.001f)
        val bottomRight = StickyFold.moved(marker, 10000f, 10000f, 400f, 500f)
        assertEquals(400f - extent, bottomRight.cx, 0.001f)
        assertEquals(500f - extent, bottomRight.cy, 0.001f)
        assertEquals(marker.copy(cx = bottomRight.cx, cy = bottomRight.cy), bottomRight)
        assertEquals(linked, bottomRight.link)
        // Infinite canvas deliberately has no paper edge.
        assertTrue(StickyFold.moved(marker, -10000f, 10000f, null, null).cx < 0f)
    }

    @Test fun anOpenNoteMovesWithoutChangingAnythingElse() {
        val e = note()
        assertEquals(e.copy(cx = 230f, cy = 280f), StickyFold.moved(e, 30f, -20f, 595f, 842f))
        val corner = StickyFold.moved(e, 10000f, 10000f, 595f, 842f)
        assertEquals(595f - e.width / 2, corner.cx, 0.001f)
        assertEquals(842f - e.height / 2, corner.cy, 0.001f)
    }

    @Test fun aNoteTallerThanThePageDoesNotJump() {
        val e = note().copy(height = 900f, cy = 400f)
        assertEquals(410f, StickyFold.moved(e, 0f, 10f, 595f, 842f).cy, 0.001f)
        assertEquals(842f, StickyFold.moved(e, 0f, 10000f, 595f, 842f).cy, 0.001f)
    }

    @Test fun paperIsTheWholeNoteAlsoWhenTurned() {
        val e = note()
        assertTrue(StickyFold.onPaper(e, 111f, 191f))
        assertFalse(StickyFold.onPaper(e, 109f, 300f))
        val turned = e.copy(rotation = 90f) // now 220 wide, 180 high
        assertTrue(StickyFold.onPaper(turned, 95f, 300f))
        assertFalse(StickyFold.onPaper(turned, 200f, 195f))
    }
    @Test fun writeAndTypeAreSeparateTargetsAndRespectViewOnly() {
        val e = note()
        val s = 13.5f
        val width = minOf(e.width * .45f, s * 4.5f)
        val center = e.cx - e.width / 2 + s * .25f + width / 2
        val y = e.cy - e.height / 2 + s * .5f
        assertEquals(StickyFold.Control.WRITE, StickyFold.hit(e, center - width / 4, y, 0f, true))
        assertEquals(StickyFold.Control.TYPE, StickyFold.hit(e, center + width / 4, y, 0f, true))
        assertNull(StickyFold.hit(e, center - width / 4, y, 0f, false))
        assertNull(StickyFold.hit(e, e.cx + e.width / 2 - s * 2.3f, y, 0f, true))
    }

    @Test fun theSwitchLeavesTheFirstLineOfTextFree() {
        val e = note()
        assertNull(StickyFold.hit(e, e.cx - e.width / 2 + 20f, e.cy - e.height / 2 + StickyMeasure.pad(e) + 2f, 3f, true))
    }

    @Test fun smallNotesCanSwitchModesWithoutAddingADeleteButton() {
        val e = note().copy(width = 48f, height = 48f)
        val s = 9f
        val width = minOf(e.width * .45f, s * 4.5f)
        val center = e.cx - e.width / 2 + s * .25f + width / 2
        val y = e.cy - e.height / 2 + s * .5f
        assertEquals(StickyFold.Control.WRITE, StickyFold.hit(e, center, y, 0f, true))
        assertEquals(StickyFold.Control.TYPE, StickyFold.hit(e.copy(writeMode = true), center, y, 0f, true))
        assertEquals(StickyFold.Control.WRITE, StickyFold.hit(e, center, y, 80f, true))
        val turned = e.copy(rotation = 90f)
        assertEquals(StickyFold.Control.WRITE, StickyFold.hit(turned, e.cx - (y - e.cy), e.cy + (center - e.cx), 80f, true))
        assertNull(StickyFold.hit(e, center, y, 0f, false))
    }

}
