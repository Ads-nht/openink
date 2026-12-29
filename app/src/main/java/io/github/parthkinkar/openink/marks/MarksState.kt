package io.github.parthkinkar.openink.marks

import android.graphics.RectF
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.ink.strokes.Stroke
import io.github.parthkinkar.openink.ai.TextFinder
import io.github.parthkinkar.openink.canvas.InkMarks
import io.github.parthkinkar.openink.canvas.InkSurfaceView
import io.github.parthkinkar.openink.canvas.InkSurfaceView.MarkSource
import io.github.parthkinkar.openink.model.Element
import io.github.parthkinkar.openink.model.StickyElement
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** An entry with what it stands for on the page: its highlighter strokes, or its sticky note. */
class MarkRow(val entry: MarkEntry, val source: MarkSource, val strokes: List<Stroke>, val note: StickyElement?) {
    val regionKey get() = source.snapshot.regionKey
}

/**
 * The open notebook's highlights, sticky notes and bookmarks, for the panel that lists them.
 * Lives as long as the notebook is open, so text read once isn't read again and filters stay.
 */
@Stable
class MarksState(private val notebookId: String, private val finder: TextFinder) {
    /** Null until the notebook has been looked through. */
    var rows by mutableStateOf<List<MarkRow>?>(null)
        private set
    /** Text under highlights is still being read. */
    var reading by mutableStateOf(false)
        private set

    var kinds by mutableStateOf(emptySet<MarkKind>())
    var colors by mutableStateOf(emptySet<Int>())
    var query by mutableStateOf("")
    var newest by mutableStateOf(false)

    /** The next change was made from the list itself: show it at once. */
    var instant = false

    /** What was read on a page, and what the page held then. */
    private class Read(val strokes: List<Stroke>, val elements: List<Element>, val how: Any, val texts: Map<MarkBox, String>)
    private val read = HashMap<String, Read>()

    private class Passage(val strokes: List<Stroke>, val shapes: List<HighlightStroke>, val box: MarkBox)

    /**
     * Looks through the notebook again; call after any change (a newer call cancels this one).
     * [how] says what can be read (handwriting, PDFs): when it changes, everything is read again.
     */
    suspend fun refresh(surface: InkSurfaceView, how: Any) {
        // While writing goes on, the list waits: the pen comes first.
        if (rows != null && !instant) delay(CHANGE_MS)
        instant = false
        val sources = surface.markSources()
        val passages = withContext(Dispatchers.Default) { sources.map(::passagesOf) }

        fun current(s: MarkSource) = read[s.snapshot.regionKey]?.takeIf { r -> r.how == how && r.elements == s.snapshot.elements && r.strokes == s.snapshot.strokes.map { it.stroke } }
        fun build() = sources.flatMapIndexed { i, s ->
            val known = read[s.snapshot.regionKey]?.texts
            rowsOf(s, passages[i]) { known?.get(it) }
        }
        val waiting = sources.indices.filter { passages[it].isNotEmpty() && current(sources[it]) == null }
        reading = waiting.isNotEmpty()
        rows = build()
        if (waiting.isEmpty()) return
        delay(READ_MS)
        for (i in waiting) {
            val s = sources[i]
            val texts = try {
                textsOf(s, passages[i])
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                passages[i].associate { it.box to "" } // the list shows a picture instead
            }
            read[s.snapshot.regionKey] = Read(s.snapshot.strokes.map { it.stroke }, s.snapshot.elements, how, texts)
            rows = build()
        }
        reading = false
    }

    private fun passagesOf(s: MarkSource): List<Passage> {
        val strokes = s.highlights.filter { it.inputs.size > 0 }
        val shapes = strokes.map { stroke ->
            var l = Float.MAX_VALUE; var t = Float.MAX_VALUE; var r = -Float.MAX_VALUE; var b = -Float.MAX_VALUE
            for (i in 0 until stroke.inputs.size) stroke.inputs[i].let { p -> l = minOf(l, p.x); r = maxOf(r, p.x); t = minOf(t, p.y); b = maxOf(b, p.y) }
            HighlightStroke(MarkBox(l, t, r, b), stroke.brush.size, stroke.brush.colorIntArgb and 0xFFFFFF, InkMarks.dateOf(stroke), InkMarks.isUnderline(stroke))
        }
        return Highlights.group(shapes).map { g -> Passage(g.map { strokes[it] }, g.map { shapes[it] }, g.map { shapes[it].box }.reduce(MarkBox::union)) }
    }

    private suspend fun textsOf(s: MarkSource, passages: List<Passage>): Map<MarkBox, String> {
        val near = passages.map { it.box.toRect() }
        val texts = finder.textsNear(notebookId, s.snapshot, near).map { words ->
            words.map { MarkWord(it.text, MarkBox(it.box.left, it.box.top, it.box.right, it.box.bottom), it.line) }
        }
        return withContext(Dispatchers.Default) {
            passages.associate { p -> p.box to texts.map { Highlights.textUnder(p.shapes, it) }.filter { it.isNotEmpty() }.joinToString(" ") }
        }
    }

    private fun rowsOf(s: MarkSource, passages: List<Passage>, text: (MarkBox) -> String?): List<MarkRow> = buildList {
        val key = s.snapshot.regionKey
        s.page?.takeIf { it.bookmarked }?.let { add(MarkRow(MarkEntry("b$key", MarkKind.BOOKMARK, s.number, null, null, it.bookmarkName, it.bookmarkedAt), s, emptyList(), null)) }
        passages.forEachIndexed { i, p ->
            add(MarkRow(MarkEntry("h$key#$i", MarkKind.HIGHLIGHT, s.number, p.box, p.shapes[0].argb, text(p.box), p.shapes.maxOf { it.at }, underline = p.shapes[0].underline), s, p.strokes, null))
        }
        for (n in s.notes) {
            val box = MarkBox(n.cx - n.width / 2, n.cy - n.height / 2, n.cx + n.width / 2, n.cy + n.height / 2)
            add(MarkRow(MarkEntry("n${n.id}", MarkKind.NOTE, s.number, box, n.fillArgb and 0xFFFFFF, n.text.trim(), n.createdAt, n.link?.text.orEmpty().trim()), s, emptyList(), n))
        }
    }

    private companion object {
        const val CHANGE_MS = 400L
        /** Reading (which can be work for the processor) waits this much longer. */
        const val READ_MS = 500L
    }
}

fun MarkBox.toRect() = RectF(left, top, right, bottom)
