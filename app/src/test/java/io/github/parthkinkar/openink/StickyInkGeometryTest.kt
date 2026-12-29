package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.NightMode
import io.github.parthkinkar.openink.canvas.StickyInkGeometry
import io.github.parthkinkar.openink.canvas.StickyFold
import io.github.parthkinkar.openink.model.LinkBox
import io.github.parthkinkar.openink.model.PassageLink
import io.github.parthkinkar.openink.model.StickyElement
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pure JVM coverage of the exact transform and clip used by the committed renderer. */
class StickyInkGeometryTest {
    private fun note() = StickyElement(
        id = "note", cx = 100f, cy = 90f, width = 120f, height = 80f, rotation = 0f,
        text = "", fontSize = 12f, textArgb = 0xFF000000.toInt(), fillArgb = 0xFFFFECB3.toInt(),
        inkBaseWidth = 120f,
    )

    @Test fun widthScalesBothAxesWhileTextHeightOnlyExtendsTheClip() {
        val base = note()
        // Keep the top-left fixed, just as text auto-fit does.
        val taller = base.copy(cy = base.cy + 30f, height = base.height + 60f)
        assertEquals(1f, StickyInkGeometry.scale(taller), 0f)
        assertEquals(StickyInkGeometry.localToRegion(base, 40f, 20f), StickyInkGeometry.localToRegion(taller, 40f, 20f))
        val resized = base.copy(cx = 160f, cy = 130f, width = 240f, height = 160f)
        assertEquals(2f, StickyInkGeometry.scale(resized), 0f)
        val start = resized.topLeft()
        val p = StickyInkGeometry.localToRegion(resized, 40f, 20f)
        assertEquals(start.first + 80f, p.first, 0.001f)
        assertEquals(start.second + 40f, p.second, 0.001f)
        assertFalse(StickyInkGeometry.containsLocal(base, 20f, 100f))
        assertTrue(StickyInkGeometry.containsLocal(taller, 20f, 100f))
    }

    @Test fun noteRotationAndTranslationAreInvertedExactly() {
        val moved = note().copy(cx = 320f, cy = -40f, rotation = 90f, width = 180f, height = 100f)
        val (left, top) = moved.topLeft()
        val p = StickyInkGeometry.localToRegion(moved, 12f, 24f)
        assertEquals(left - 36f, p.first, 0.001f)
        assertEquals(top + 18f, p.second, 0.001f)
        val local = StickyInkGeometry.regionToLocal(moved, p.first, p.second)
        assertEquals(12f, local.first, 0.001f)
        assertEquals(24f, local.second, 0.001f)
    }

    @Test fun clippingRejectsTheFoldedCornerAndOutsideEdges() {
        val e = note().copy(width = 240f, height = 160f)
        assertTrue(StickyInkGeometry.containsLocal(e, 0f, 0f))
        assertTrue(StickyInkGeometry.containsLocal(e, 90f, 70f))
        assertFalse(StickyInkGeometry.containsLocal(e, 120f, 80f))
        assertFalse(StickyInkGeometry.containsLocal(e, -0.1f, 10f))
        assertFalse(StickyInkGeometry.containsLocal(e, 10f, 80.1f))
        assertFalse(StickyInkGeometry.containsLocal(e, Float.NaN, 1f))
    }

    @Test fun foldingKeepsOpenInkCoordinatesAndMarkerMoveCarriesTheOrigin() {
        val e = note().copy(rotation = 33f, width = 180f, height = 110f)
        val folded = e.fold()
        assertEquals(StickyInkGeometry.scale(e), StickyInkGeometry.scale(folded), 0f)
        val expected = StickyInkGeometry.localToRegion(e, 18f, 39f)
        val reopened = StickyInkGeometry.localToRegion(folded.opened(), 18f, 39f)
        assertEquals(expected.first, reopened.first, 0.001f)
        assertEquals(expected.second, reopened.second, 0.001f)
        val moved = folded.copy(cx = folded.cx + 15f, cy = folded.cy - 8f)
        val point = StickyInkGeometry.localToRegion(moved.opened(), 18f, 39f)
        assertEquals(expected.first + 15f, point.first, 0.001f)
        assertEquals(expected.second - 8f, point.second, 0.001f)
    }

    @Test fun newUpstreamOpenAndFoldedDragCarryTheInkOriginAndMode() {
        val link = PassageLink("page", listOf(LinkBox(3f, 4f, 30f, 12f)), "Passage", 3)
        val e = note().copy(rotation = 25f, text = "Write and type", writeMode = true, link = link)
        val oldPoint = StickyInkGeometry.localToRegion(e, 18f, 39f)
        val openMoved = StickyFold.moved(e, 44f, 31f, null, null)
        assertEquals(e.copy(cx = e.cx + 44f, cy = e.cy + 31f), openMoved)
        val folded = e.fold()
        val foldedMoved = StickyFold.moved(folded, 44f, 31f, null, null)
        assertEquals(folded.copy(cx = folded.cx + 44f, cy = folded.cy + 31f), foldedMoved)
        for (moved in listOf(openMoved, foldedMoved.opened())) {
            val point = StickyInkGeometry.localToRegion(moved, 18f, 39f)
            assertEquals(oldPoint.first + 44f, point.first, 0.001f)
            assertEquals(oldPoint.second + 31f, point.second, 0.001f)
            assertEquals(link, moved.link)
            assertEquals(e.inkBaseWidth, moved.inkBaseWidth, 0f)
            assertTrue(moved.writeMode)
        }
    }

    @Test fun shorteningTypedTextCannotCutInkAtTheFoldedOffCorner() {
        val taller = note().copy(height = 300f)
        val required = StickyInkGeometry.requiredHeightForInkBounds(taller, 119f, 200f)
        assertEquals(212.2f, required, 0.001f)
        assertFalse(StickyInkGeometry.containsLocal(taller.copy(height = 200f), 119f, 200f))
        assertTrue(StickyInkGeometry.containsLocal(taller.copy(height = required), 119f, 200f))
        assertEquals(200f, StickyInkGeometry.requiredHeightForInkBounds(taller, 90f, 200f), 0f)
        val resized = taller.copy(width = 240f)
        assertEquals(required * 2f, StickyInkGeometry.requiredHeightForInkBounds(resized, 119f, 200f), 0.001f)
        assertEquals(required, StickyInkGeometry.requiredHeightForInkBounds(taller.fold(), 119f, 200f), 0.001f)
    }

    @Test fun invalidLegacyBaseWidthCannotIntroduceInfiniteTransforms() {
        assertEquals(1f, StickyInkGeometry.scale(120f, 0f), 0f)
        assertEquals(1f, StickyInkGeometry.scale(120f, Float.NaN), 0f)
        assertEquals(1f, StickyInkGeometry.scale(Float.MAX_VALUE, Float.MIN_VALUE), 0f)
        assertEquals(0.5f, StickyInkGeometry.scale(60f, 120f), 0f)
    }

    @Test fun stickyNightContrastUsesTheFillAndKeepsHighlighterAlpha() {
        val yellow = 0xFFFFECB3.toInt()
        assertEquals(0xFF000000.toInt(), NightMode.onFill(0xFF000000.toInt(), yellow))
        val colouredMark = 0x60C00000
        assertEquals(0x60, NightMode.onFill(colouredMark, yellow) ushr 24)
        val white = 0xFFFFFFFF.toInt()
        assertEquals(NightMode.ink(0xFF000000.toInt()), NightMode.onFill(0xFF000000.toInt(), white))
    }
}
