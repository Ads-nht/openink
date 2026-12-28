package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.audio.Bookmark
import io.github.parthkinkar.openink.audio.Bookmarks
import io.github.parthkinkar.openink.audio.InkMark
import io.github.parthkinkar.openink.audio.InkMarkBlock
import io.github.parthkinkar.openink.audio.InkPlayback
import io.github.parthkinkar.openink.audio.Recording
import io.github.parthkinkar.openink.audio.Quiet
import io.github.parthkinkar.openink.audio.RecordingIndex
import io.github.parthkinkar.openink.audio.Silence
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream

class RecordingTest {
    private fun bytes(marks: List<InkMark?>) = ByteArrayOutputStream().also { InkMarkBlock.write(DataOutputStream(it), marks) }.toByteArray()
    private fun read(b: ByteArray) = InkMarkBlock.read(DataInputStream(ByteArrayInputStream(b)))

    @Test fun marksSurviveSaving() {
        val marks = listOf(null, InkMark("a", 5), InkMark("b", 4_000_000_000), null, InkMark("a", 9))
        assertEquals(mapOf(1 to marks[1], 2 to marks[2], 4 to marks[4]), read(bytes(marks)))
    }

    @Test fun pagesWithoutMarksStayAsTheyWere() {
        assertEquals(0, bytes(listOf(null, null)).size)
        assertTrue(read(ByteArray(0)).isEmpty())
    }

    @Test fun damagedMarksNeverThrow() {
        val good = bytes(listOf(InkMark("abc", 1), InkMark("d", 2)))
        for (n in good.indices) read(good.copyOf(n))
        val r = java.util.Random(1)
        repeat(3000) {
            val b = good.clone()
            repeat(3) { b[r.nextInt(b.size)] = r.nextInt().toByte() }
            read(b)
        }
    }

    @Test fun listSurvivesSavingAndRefusesOddIds() {
        val list = listOf(Recording("x-1", "Lecture \"3\"", 10, 20), Recording("y", "B", 1, 2))
        assertEquals(list, RecordingIndex.parse(RecordingIndex.write(list)))
        assertTrue(RecordingIndex.parse(RecordingIndex.write(listOf(Recording("../../a", "n", 1, 1)))).isEmpty())
        assertTrue(RecordingIndex.parse("{}").isEmpty())
    }

    @Test fun namesCountOn() {
        assertEquals("Recording 1", RecordingIndex.nextName(emptyList()))
        assertEquals("Recording 8", RecordingIndex.nextName(listOf(Recording("a", "Recording 7", 0, 0), Recording("b", "Physics", 0, 0), Recording("c", "Recording 2", 0, 0))))
    }

    @Test fun laterWritingIsPaleThenFull() {
        assertEquals(InkPlayback.PALE, InkPlayback.alpha(1000, 999))
        assertEquals(1f, InkPlayback.alpha(1000, 1000 + InkPlayback.FADE_MS))
        val steps = (0..InkPlayback.FADE_MS step 10).map { InkPlayback.alpha(1000, 1000 + it) }
        assertEquals(steps.sorted(), steps)
    }

    /** Every change in how strongly something is drawn must ask for a redraw, in both directions. */
    @Test fun redrawsWheneverSomethingChanges() {
        val r = java.util.Random(2)
        repeat(3000) {
            val times = LongArray(1 + r.nextInt(6)) { r.nextInt(5000).toLong() }.apply { sort() }
            val a = r.nextInt(6000).toLong()
            val b = (a + r.nextInt(1200) - 600).coerceAtLeast(0)
            if (times.any { InkPlayback.alpha(it, a) != InkPlayback.alpha(it, b) }) assertTrue(InkPlayback.changes(times, a, b))
        }
        assertFalse(InkPlayback.changes(longArrayOf(100, 9000), 2000, 3000))
    }

    @Test fun countsStrokesSoFar() {
        val t = longArrayOf(10, 20, 20, 30)
        assertEquals(listOf(0, 1, 3, 4), listOf(9L, 10L, 25L, 99L).map { InkPlayback.countUpTo(t, it) })
    }

    @Test fun aTapStartsAtTheWordsFirstStroke() {
        fun p(ms: Long, x: Float, y: Float = 0f) = InkPlayback.Piece(ms, x, y, x + 6, y + 10)
        val pieces = listOf(p(1000, 0f), p(1300, 8f), p(3000, 40f), p(3200, 48f), p(3500, 56f), p(9000, 64f), p(9100, 0f, 60f))
        assertEquals(3000, InkPlayback.wordStart(pieces, 4)) // not into the word before
        assertEquals(1000, InkPlayback.wordStart(pieces, 1))
        assertEquals(9000, InkPlayback.wordStart(pieces, 5)) // added much later
        assertEquals(9100, InkPlayback.wordStart(pieces, 6)) // another line
        assertEquals(0, InkPlayback.startFor(1000))
        assertEquals(6000, InkPlayback.startFor(9000))
    }

    @Test fun clocks() {
        assertEquals(listOf("0:00", "4:05", "1:02:09"), listOf(-5L, 245_900L, 3_729_000L).map(InkPlayback::clock))
    }

    // ---- Bookmarks

    @Test fun bookmarksSurviveSavingAndOldListsHaveNone() {
        val list = listOf(Recording("x", "A", 1, 9000, listOf(Bookmark(10, "Exam \"1\""), Bookmark(5000, "Bookmark 2"))), Recording("y", "B", 1, 2))
        assertEquals(list, RecordingIndex.parse(RecordingIndex.write(list)))
        assertFalse(RecordingIndex.write(listOf(list[1])).contains("bookmarks"))
        assertEquals(emptyList<Bookmark>(), RecordingIndex.parse("""{"recordings":[{"id":"a","name":"n","createdAt":1,"durationMs":2}]}""")[0].bookmarks)
    }

    @Test fun bookmarksCountOnAndStaySorted() {
        var l = Bookmarks.add(emptyList(), 8000)
        l = Bookmarks.add(l, 2000)
        assertEquals(listOf(Bookmark(2000, "Bookmark 2"), Bookmark(8000, "Bookmark 1")), l)
        assertTrue(Bookmarks.add(l, 8900) === l) // a double tap
        l = Bookmarks.rename(l, 2000, "Exam")
        assertEquals("Exam", l[0].name)
        assertEquals(listOf(Bookmark(8000, "Bookmark 1")), Bookmarks.delete(l, 2000))
    }

    @Test fun writingOfTheLastPauseShowsAtTheEnd() {
        // Written while paused at 10.05 s; the file turned out 10 s long.
        assertEquals(1f, InkPlayback.alpha(10_050, InkPlayback.shown(9_900, 10_000)))
        assertEquals(5000L, InkPlayback.shown(5000, 10_000))
    }

    // ---- Quiet parts

    /** Loudness from (seconds, dB) pieces, with a little unevenness. */
    private fun sound(vararg pieces: Pair<Double, Float>): FloatArray {
        val r = java.util.Random(7)
        return pieces.flatMap { (s, db) -> List((s * 1000 / Silence.STEP_MS).toInt()) { db + r.nextFloat() * 3 - 1.5f } }.toFloatArray()
    }

    @Test fun longQuietPartsAreFound() {
        val q = Silence.find(sound(5.0 to -25f, 4.0 to -60f, 5.0 to -25f, 1.0 to -60f, 5.0 to -25f))
        assertEquals(listOf(Quiet(5000 + Silence.KEEP_MS, 9000 - Silence.KEEP_MS)), q)
    }

    @Test fun quietStartAndEndGoWhole() {
        assertEquals(listOf(Quiet(0, 3000 - Silence.KEEP_MS), Quiet(8000 + Silence.KEEP_MS, 12_000)), Silence.find(sound(3.0 to -55f, 5.0 to -20f, 4.0 to -55f)))
    }

    @Test fun clicksDontEndTheQuiet() {
        assertEquals(1, Silence.find(sound(5.0 to -25f, 2.0 to -60f, 0.1 to -20f, 2.0 to -60f, 5.0 to -25f)).size)
        assertEquals(2, Silence.find(sound(5.0 to -25f, 3.0 to -60f, 0.5 to -25f, 3.0 to -60f, 5.0 to -25f)).size)
    }

    @Test fun evenSoundIsNeverSkipped() {
        assertTrue(Silence.find(sound(60.0 to -30f)).isEmpty())
        assertTrue(Silence.find(sound(60.0 to -88f)).isEmpty())
        assertTrue(Silence.find(FloatArray(0)).isEmpty())
        // A softer voice after a loud one is still a voice.
        assertTrue(Silence.find(sound(20.0 to -20f, 20.0 to -34f, 6.0 to -65f)).none { it.start in 20_000..39_000 })
    }

    @Test fun playingJumpsOverTheQuiet() {
        val q = listOf(Quiet(1000, 5000), Quiet(8000, 20_000))
        assertEquals(null, Silence.jump(q, 999))
        assertEquals(5000L, Silence.jump(q, 1000))
        assertEquals(null, Silence.jump(q, 5000))
        assertEquals(20_000L, Silence.jump(q, 12_000))
        assertEquals(null, Silence.jump(emptyList(), 5))
    }

    @Test fun tenSecondsCountOnlyWhatIsHeard() {
        val q = listOf(Quiet(5000, 25_000))
        // Back from 2 s after the quiet: 2 s there and 3 s before it.
        assertEquals(2000L, Silence.move(q, 27_000, -5000))
        assertEquals(0L, Silence.move(q, 27_000, -60_000))
        assertEquals(28_000L, Silence.move(q, 4000, 4000))
        assertEquals(4500L, Silence.move(q, 4000, 500))
        assertEquals(26_000L, Silence.move(q, 30_000, -4000))
    }

    @Test fun quietPartsSurviveSaving() {
        val q = listOf(Quiet(0, 2700), Quiet(9_000_000_000, 9_000_003_000))
        assertEquals(q, Silence.parse(Silence.write(q)))
    }
}
