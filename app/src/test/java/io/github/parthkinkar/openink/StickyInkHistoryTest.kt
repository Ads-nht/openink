package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.StickyInkHistory
import io.github.parthkinkar.openink.model.Element
import io.github.parthkinkar.openink.model.StickyElement
import io.github.parthkinkar.openink.model.TextElement
import org.junit.Assert.*
import org.junit.Test

class StickyInkHistoryTest {
    private fun note(id: String = "note") =
        StickyElement(id, 90f, 90f, 180f, 180f, 0f, "", 12f, 0xff000000.toInt(), 0xffffe08a.toInt())

    @Test fun createToggleFirstInkUndoAndRedoKeepsExactlyOneNoteAndExplicitEmptyInk() {
        val history = StickyInkHistory()
        val created = note()
        val write = created.copy(writeMode = true)
        // Native Stroke cannot be constructed in the ordinary Android JVM test. Both these
        // snapshots stand for the first-ink history's positive-width states; their width
        // metadata drives this regression, independent of the native samples.
        val authoritativeEmpty = write.copy(inkBaseWidth = 180f)
        val drawn = authoritativeEmpty
        val neighbor = note("other")
        val elements = mutableListOf<Element>(neighbor, drawn)
        val pos = mapOf(created.id to 1)

        history.apply(elements, listOf(drawn), listOf(authoritativeEmpty), pos) // undo first ink
        assertEquals(listOf(neighbor, authoritativeEmpty), elements)
        history.apply(elements, listOf(write), listOf(created), pos) // undo Write toggle
        val emptyType = created.copy(inkBaseWidth = 180f)
        assertEquals(listOf(neighbor, emptyType), elements)
        history.apply(elements, listOf(created), emptyList(), emptyMap()) // undo create
        assertEquals(listOf(neighbor), elements)

        history.apply(elements, emptyList(), listOf(created), pos) // redo create
        assertEquals(listOf(neighbor, emptyType), elements)
        history.apply(elements, listOf(created), listOf(write), pos) // redo toggle
        assertEquals(listOf(neighbor, authoritativeEmpty), elements)
        history.apply(elements, listOf(authoritativeEmpty), listOf(drawn), pos) // redo ink
        assertEquals(listOf(neighbor, drawn), elements)
    }

    @Test fun historyEquivalenceIsRestrictedToOtherwiseIdenticalEmptyStickyStates() {
        val history = StickyInkHistory()
        val e = note()
        val authoritative = e.copy(inkBaseWidth = 180f)
        assertTrue(history.sameState(e, authoritative))
        assertTrue(history.sameState(authoritative, e))
        assertFalse(history.sameState(authoritative, e.copy(writeMode = true)))
        assertFalse(history.sameState(authoritative, e.copy(id = "other")))
        assertFalse(history.sameState(authoritative, e.copy(text = "different")))
        assertFalse(history.sameState(authoritative, e.copy(inkBaseWidth = 220f)))
        val text = TextElement("text", 0f, 0f, 20f, 20f, 0f, "", 12f, 0)
        assertFalse(history.sameState(text, text.copy(text = "different")))
    }

    @Test fun resettingHistoryDoesNotInventAuthorityForNewNotes() {
        val history = StickyInkHistory()
        val e = note()
        val elements = mutableListOf<Element>()
        history.apply(elements, emptyList(), listOf(e.copy(inkBaseWidth = 180f)), emptyMap())
        history.apply(elements, listOf(e), emptyList(), emptyMap())
        history.clear()
        history.apply(elements, emptyList(), listOf(e), emptyMap())
        assertEquals(listOf(e), elements)
    }
}
