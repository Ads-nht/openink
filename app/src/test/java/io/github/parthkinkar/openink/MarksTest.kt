package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.audio.InkDateBlock
import io.github.parthkinkar.openink.audio.InkMark
import io.github.parthkinkar.openink.audio.InkMarkBlock
import io.github.parthkinkar.openink.marks.HighlightStroke
import io.github.parthkinkar.openink.marks.Highlights
import io.github.parthkinkar.openink.marks.MarkBox
import io.github.parthkinkar.openink.marks.MarkEntry
import io.github.parthkinkar.openink.marks.MarkKind
import io.github.parthkinkar.openink.marks.MarkList
import io.github.parthkinkar.openink.marks.MarkWord
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream

/** The list of highlights, sticky notes and bookmarks. */
class MarksTest {
    private val yellow = 0xF59F00
    private fun stroke(l: Float, r: Float, y: Float, argb: Int = yellow, at: Long = 0, size: Float = 12f) =
        HighlightStroke(MarkBox(l, y, r, y), size, argb, at)

    /** Lines of words of 40 points, 10 apart, a line every 16 points from y = 100. */
    private fun page(vararg lines: String) = lines.flatMapIndexed { n, line ->
        line.split(' ').mapIndexed { i, w -> MarkWord(w, MarkBox(50f + i * 50, 100f + n * 16, 90f + i * 50, 112f + n * 16), n) }
    }

    @Test fun linesOfOnePassageAreOneEntry() {
        // From the middle of a line, a full line, and the start of the third.
        val s = listOf(stroke(200f, 500f, 106f), stroke(50f, 500f, 122f), stroke(50f, 150f, 138f))
        assertEquals(listOf(listOf(0, 1, 2)), Highlights.group(s))
    }

    @Test fun separateHighlightsStaySeparate() {
        assertEquals(2, Highlights.group(listOf(stroke(50f, 100f, 106f), stroke(50f, 200f, 122f))).size) // list items
        assertEquals(2, Highlights.group(listOf(stroke(50f, 500f, 106f), stroke(50f, 500f, 122f, argb = 1))).size) // colours
        assertEquals(2, Highlights.group(listOf(stroke(50f, 500f, 106f), stroke(50f, 500f, 200f))).size) // far below
        assertEquals(2, Highlights.group(listOf(stroke(50f, 100f, 106f), stroke(300f, 400f, 106f))).size) // far along
        assertEquals(2, Highlights.group(listOf(stroke(50f, 500f, 106f, at = 1_000), stroke(50f, 500f, 122f, at = 9_000_000))).size) // another day
        assertEquals(1, Highlights.group(listOf(stroke(300f, 500f, 106f, at = 5), stroke(50f, 90f, 122f, at = 5))).size) // one action
        assertTrue(Highlights.group(emptyList()).isEmpty())
    }

    @Test fun wordsUnderAHighlight() {
        val words = page("one two three four", "five six exam-", "ple done")
        assertEquals("two three", Highlights.textUnder(listOf(stroke(98f, 192f, 106f)), words))
        // Thick ink on one line doesn't take the lines around it.
        assertEquals("five six", Highlights.textUnder(listOf(stroke(50f, 145f, 122f, size = 30f)), words))
        // A divided word is joined; words left out show as a gap.
        assertEquals("example", Highlights.textUnder(listOf(stroke(150f, 190f, 122f), stroke(50f, 90f, 138f)), words))
        assertEquals("one … four", Highlights.textUnder(listOf(stroke(50f, 90f, 106f), stroke(200f, 240f, 106f)), words))
        // A scribble over several lines takes them all.
        assertEquals("one five", Highlights.textUnder(listOf(HighlightStroke(MarkBox(50f, 104f, 90f, 124f), 10f, 0, 0)), words).replace(" … ", " "))
        assertEquals("", Highlights.textUnder(listOf(stroke(50f, 90f, 400f)), words))
    }

    private fun entry(id: String, kind: MarkKind, page: Int?, top: Float, rgb: Int?, text: String?, at: Long = 0) =
        MarkEntry(id, kind, page, if (kind == MarkKind.BOOKMARK) null else MarkBox(0f, top, 10f, top + 10), rgb, text, at)

    private val list = listOf(
        entry("c", MarkKind.HIGHLIGHT, 2, 300f, yellow, "Second law"),
        entry("a", MarkKind.NOTE, 1, 50f, 5, "Ask about\nthe exam", at = 10),
        entry("d", MarkKind.BOOKMARK, 2, 0f, null, "Formulas", at = 30),
        entry("b", MarkKind.HIGHLIGHT, 1, 80f, yellow, "", at = 20),
    )

    @Test fun filterSearchAndSort() {
        fun ids(kinds: Set<MarkKind> = emptySet(), colors: Set<Int> = emptySet(), q: String = "", newest: Boolean = false) =
            MarkList.shown(list, kinds, colors, q, newest).joinToString("") { it.id }
        assertEquals("abdc", ids())
        assertEquals("dbac", ids(newest = true))
        assertEquals("bc", ids(kinds = setOf(MarkKind.HIGHLIGHT)))
        assertEquals("a", ids(colors = setOf(5)))
        assertEquals("c", ids(q = "LAW second"))
        assertEquals(listOf(yellow, 5), MarkList.colors(list))
    }

    @Test fun summary() {
        assertEquals(
            "Physics\n\nPage 1\n- Note: Ask about / the exam\n- Highlight (no text)\n\nPage 2 (bookmarked: Formulas)\n- \"Second law\"\n",
            MarkList.summary("Physics", MarkList.shown(list, emptySet(), emptySet(), "", false), false),
        )
        assertEquals("Physics\n\n- Bookmark: Formulas (page 2)\n", MarkList.summary("Physics", listOf(list[2]), true))
        assertEquals("Map\n\n- \"x\"\n", MarkList.summary("Map", listOf(entry("x", MarkKind.HIGHLIGHT, null, 0f, 1, "x")), false))
    }

    /** Dates and recording marks both follow the ink; either can be missing. */
    @Test fun datesAreSavedAfterTheRecordingMarks() {
        for (marks in listOf(listOf(null, InkMark("r", 7)), listOf(null, null))) for (dates in listOf(listOf(0L, 99L), listOf(0L, 0L))) {
            val bytes = ByteArrayOutputStream().also { o -> DataOutputStream(o).let { InkMarkBlock.write(it, marks); InkDateBlock.write(it, dates) } }.toByteArray()
            val data = DataInputStream(ByteArrayInputStream(bytes))
            assertEquals(marks[1]?.let { mapOf(1 to it) }.orEmpty(), InkMarkBlock.read(data))
            assertEquals(if (dates[1] == 0L) emptyMap() else mapOf(1 to 99L), InkDateBlock.read(data))
        }
    }

    private fun under(l: Float, y: Float, r: Float, at: Long = 5) = HighlightStroke(MarkBox(l, y, r, y), 1f, 0, at, underline = true)

    @Test
    fun underlinesOfOneTapAreOnePassage() {
        val strokes = listOf(under(10f, 20f, 90f), under(10f, 40f, 60f), under(10f, 60f, 60f, at = 9))
        assertEquals(listOf(listOf(0, 1), listOf(2)), Highlights.group(strokes).map { it.sorted() })
    }

    @Test
    fun anUnderlineReadsTheLineAboveIt() {
        val words = listOf("one", "two").mapIndexed { i, t -> MarkWord(t, MarkBox(10f + i * 40, 100f, 40f + i * 40, 112f), 0) } +
            listOf("three", "four").mapIndexed { i, t -> MarkWord(t, MarkBox(10f + i * 40, 116f, 40f + i * 40, 128f), 1) }
        assertEquals("one two", Highlights.textUnder(listOf(under(10f, 112f, 80f)), words))
        assertEquals("one", Highlights.textUnder(listOf(under(10f, 113f, 40f)), words))
        assertEquals("two three", Highlights.textUnder(listOf(under(50f, 112f, 80f), under(10f, 128f, 40f)), words))
        assertEquals("", Highlights.textUnder(listOf(under(10f, 99f, 80f)), words))
        val equation = listOf(MarkWord("a", MarkBox(10f, 100f, 20f, 112f), 0), MarkWord("=", MarkBox(24f, 104f, 34f, 107f), 0), MarkWord("b", MarkBox(38f, 100f, 48f, 112f), 0))
        assertEquals("a = b", Highlights.textUnder(listOf(under(10f, 112f, 48f)), equation))
    }
}
