package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.ObjectEraser
import io.github.parthkinkar.openink.canvas.TapeErase
import io.github.parthkinkar.openink.canvas.TapeFade
import io.github.parthkinkar.openink.canvas.TapeTap
import io.github.parthkinkar.openink.canvas.TapeReveal
import io.github.parthkinkar.openink.canvas.strip
import io.github.parthkinkar.openink.model.TapePattern
import io.github.parthkinkar.openink.model.TapeStyle
import io.github.parthkinkar.openink.storage.ElementCodec
import org.junit.Assert.*
import org.junit.Test

class TapeTest {
    private val style = TapeStyle(0x00112233, 12f)
    private val tape = style.strip("a", 0f, 0f, 100f, 0f)!!

    @Test fun dragHasFixedThicknessAndFollowsBothEndpoints() {
        val diagonal = style.strip("b", 30f, 40f, 0f, 0f)!!
        assertEquals(50f, diagonal.width, 0.001f)
        assertEquals(12f, diagonal.height, 0f)
        assertEquals(-126.87f, diagonal.rotation, 0.01f)
        assertEquals(15f, diagonal.cx, 0f)
        assertEquals(20f, diagonal.cy, 0f)
        assertNull(style.strip("c", 5f, 5f, 5f, 5f))
        assertNull(style.strip("c", Float.NaN, 5f, 5f, 5f))
    }

    @Test fun roundTripAfterLassoPlacementIsOpaqueAndCovered() {
        for (pattern in TapePattern.entries) {
            val moved = tape.copy(pattern = pattern).placed(-12f, 300f, 200f, 24f, 90f)
            val json = ElementCodec.encode(listOf(moved.copy(color = 0x00112233)))
            assertEquals(moved, ElementCodec.decode(json).single())
            assertFalse(json.contains("reveal", ignoreCase = true))
            assertFalse(TapeReveal().revealed(moved.id))
        }
    }

    @Test fun tapDuringHoverTogglesPersistentState() {
        val state = TapeReveal()
        state.hover("a")
        assertTrue(state.revealed("a"))
        state.hover("b")
        assertFalse(state.revealed("a"))
        state.tap("b")
        state.hover(null)
        assertTrue(state.revealed("b"))
        state.hover("b")
        state.tap("b")
        assertFalse(state.revealed("b"))
        state.tap("a")
        state.clear()
        assertFalse(state.revealed("a"))
    }

    @Test fun peekFadesToReadableTranslucencyAndClosesToOpaque() {
        val fade = TapeFade()
        assertEquals(TapeFade.Frame(255, false), fade.frame("a", false, 0))
        assertEquals(TapeFade.Frame(255, true), fade.frame("a", true, 10))
        assertTrue(fade.frame("a", true, 85).alpha in 45..254)
        assertEquals(TapeFade.Frame(44, false), fade.frame("a", true, 160))
        assertEquals(TapeFade.Frame(44, true), fade.frame("a", false, 200))
        assertEquals(TapeFade.Frame(255, false), fade.frame("a", false, 350))
        assertEquals(TapeFade.Frame(255, false), fade.frame("b", false, 350))
    }

    @Test fun interruptedFadeStartsFromCurrentAlphaAndResetClosesImmediately() {
        val fade = TapeFade()
        fade.frame("a", true, 0)
        val mid = fade.frame("a", true, 60)
        assertEquals(mid.alpha, fade.frame("a", false, 60).alpha)
        val returnFrame = fade.frame("a", false, 90)
        assertTrue(returnFrame.alpha > mid.alpha)
        assertEquals(returnFrame.alpha, fade.frame("a", true, 90).alpha)
        fade.forget("a")
        assertEquals(TapeFade.Frame(255, false), fade.frame("a", false, 91))
        fade.frame("b", true, 0)
        fade.clear()
        assertEquals(TapeFade.Frame(255, false), fade.frame("b", false, 200))
    }

    @Test fun fastSwipeAndRotatedCornerUseTheActualStrip() {
        val vertical = tape.copy(rotation = 90f)
        assertTrue(ObjectEraser.touches(vertical, -80f, 40f, 120f, 40f, 0f))
        assertFalse(ObjectEraser.touches(vertical, 70f, 0f, 70f, 0f, 2f))
        assertFalse(ObjectEraser.touches(tape, -2f, -8f, -2f, -8f, 2f))
        assertTrue(ObjectEraser.touches(tape, 50f, 7f, 50f, 7f, 2f))
    }

    @Test fun swipeBecomesTapeOnlyUntilLiftEvenAfterLeavingTheLastCover() {
        val swipe = TapeErase()
        val ink = mutableListOf("first", "answer", "last")
        swipe.snapshot("page", ink)
        ink[1] = "cut"
        swipe.hit("page", tape)
        assertEquals(listOf("first", "answer", "last"), ink)
        assertTrue(swipe.pending("a"))
        swipe.hit("page", tape)
        swipe.hit("other", tape.copy(id = "b"))
        assertTrue(swipe.tapeOnly)
        assertEquals(listOf("a", "b"), swipe.finish(false).map { it.second.id })
        assertFalse(swipe.tapeOnly)
        swipe.snapshot("page", ink)
        ink.clear()
        swipe.finish(false)
        assertTrue(ink.isEmpty())
    }

    @Test fun onlyAShortSinglePointerTapCanToggle() {
        val tap = TapeTap(0f, 0f, 8)
        tap.sample(3f, 4f)
        assertTrue(tap.accepts(quick = true, palm = false))
        assertFalse(tap.accepts(quick = false, palm = false))
        assertFalse(tap.accepts(quick = true, palm = true))
        tap.sample(30f, 0f)
        tap.sample(0f, 0f)
        assertFalse(tap.accepts(quick = true, palm = false))
        val pinch = TapeTap(0f, 0f, 8)
        pinch.cancel()
        assertFalse(pinch.accepts(quick = true, palm = false))
    }

    @Test fun cancellationDropsAllPendingRemovals() {
        val swipe = TapeErase()
        swipe.hit("page", tape)
        assertTrue(swipe.finish(true).isEmpty())
        assertFalse(swipe.pending("a"))
        assertFalse(swipe.tapeOnly)
    }
}
