package io.github.parthkinkar.openink.canvas

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.text.TextPaint
import android.text.TextUtils
import io.github.parthkinkar.openink.model.Element
import io.github.parthkinkar.openink.model.LinkBox
import io.github.parthkinkar.openink.model.PassageLink
import io.github.parthkinkar.openink.model.StickyElement
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/**
 * Sticky notes linked to a passage (some text, or an area of a page): the line under the passage,
 * the small reference at the top of the note, and where a new note goes. The link itself is
 * [PassageLink]; the PDF and the ink are never changed.
 */
object PassageLinks {

    // ---- Pure rules (unit-tested) ------------------------------------------------------------

    /** What the reference says: "p. 12 · “The mitochondria…”". Without [page] (canvas, or the page is gone) only the quote. */
    fun label(link: PassageLink, page: Int?): String {
        val quote = link.text.trim().replace(Regex("\\s+"), " ")
        return listOfNotNull(page?.let { "p. $it" }, if (quote.isEmpty()) "Marked area" else "“$quote”").joinToString(" · ")
    }

    /**
     * The top-left corner for a new note of [w] × [h] about [passage]: beside it, or under or above
     * it, on the [page] (null: no edges) and as far as possible in [view], clear of [taken] notes.
     */
    fun place(passage: LinkBox, page: LinkBox?, view: LinkBox, w: Float, h: Float, taken: List<LinkBox> = emptyList()): Pair<Float, Float> {
        val area = page?.let { LinkBox(max(it.left, view.left), max(it.top, view.top), min(it.right, view.right), min(it.bottom, view.bottom)) } ?: view
        fun clamp(v: Float, from: Float, to: Float) = if (to < from) from else v.coerceIn(from, to)
        fun spots(a: LinkBox): List<LinkBox> {
            val x = clamp(passage.left, a.left, a.right - w)
            val y = clamp(passage.top, a.top, a.bottom - h)
            return listOf(
                passage.right + GAP to y, passage.left - GAP - w to y, x to passage.bottom + GAP, x to passage.top - GAP - h,
            ).map { (l, t) -> LinkBox(l, t, l + w, t + h) }
        }
        fun inside(b: LinkBox, a: LinkBox) = b.left >= a.left - 0.5f && b.right <= a.right + 0.5f && b.top >= a.top - 0.5f && b.bottom <= a.bottom + 0.5f
        val seen = spots(area).filter { inside(it, area) }
        val onPage = if (page == null) emptyList() else spots(page).filter { inside(it, page) }
        val best = seen.firstOrNull { s -> taken.none { it.meets(s) } } ?: seen.firstOrNull()
            ?: onPage.firstOrNull { s -> taken.none { it.meets(s) } } ?: onPage.firstOrNull()
        if (best != null) return best.left to best.top
        // No room anywhere (a passage as big as the page): in a corner of what's seen.
        return clamp(area.right - w, page?.left ?: -Float.MAX_VALUE, Float.MAX_VALUE) to clamp(area.top, page?.top ?: -Float.MAX_VALUE, Float.MAX_VALUE)
    }

    private const val GAP = 14f

    /** The closest points of two boxes, as x0, y0, x1, y1 (from [a] to [b]). */
    fun shortest(a: LinkBox, b: LinkBox): FloatArray {
        fun axis(a0: Float, a1: Float, b0: Float, b1: Float): Pair<Float, Float> = when {
            a1 < b0 -> a1 to b0
            b1 < a0 -> a0 to b1
            else -> ((max(a0, b0) + min(a1, b1)) / 2).let { it to it }
        }
        val (x0, x1) = axis(a.left, a.right, b.left, b.right)
        val (y0, y1) = axis(a.top, a.bottom, b.top, b.bottom)
        return floatArrayOf(x0, y0, x1, y1)
    }

    /**
     * How far to scroll up for the keyboard under a linked note being typed in: [need] would show all
     * of it, but the note's top stays in view, and its passage's top too if [room] is left to type.
     */
    fun keyboardScroll(need: Float, noteTop: Float, passageTop: Float, viewTop: Float, viewBottom: Float, room: Float): Float {
        val passage = minOf(noteTop, passageTop) - viewTop
        val limit = if (passage >= 0 && noteTop - minOf(need, passage) + room <= viewBottom) passage else noteTop - viewTop
        return minOf(need, max(limit, 0f))
    }

    /** Copies of objects on a duplicated page: links to the page itself lead to the copy. */
    fun moved(e: Element, from: String, to: String): Element {
        val link = (e as? StickyElement)?.link?.takeIf { it.region == from } ?: return e
        return e.copy(link = link.copy(region = to))
    }

    /** [e] as it's drawn: its reference with the page number it has now. */
    fun numbered(e: Element, number: (region: String) -> Int?): Element {
        val link = (e as? StickyElement)?.link ?: return e
        val page = number(link.region)
        return if (page == link.page) e else e.copy(link = link.copy(page = page))
    }

    /** The linked notes in [elements], by the page (or canvas) their passage is on. */
    fun byRegion(elements: Sequence<Pair<String, List<Element>>>): Map<String, List<Pair<String, StickyElement>>> {
        val out = HashMap<String, MutableList<Pair<String, StickyElement>>>()
        for ((key, list) in elements) for (e in list) {
            val link = (e as? StickyElement)?.link ?: continue
            out.getOrPut(link.region) { ArrayList() } += key to e
        }
        return out
    }

    /** Whether a point is on the reference of an open note (both in region coordinates). */
    fun hitsReference(e: StickyElement, x: Float, y: Float, slop: Float): Boolean {
        if (e.link == null || e.folded) return false
        val a = Math.toRadians(-e.rotation.toDouble())
        val dx = x - e.cx
        val dy = y - e.cy
        val lx = (dx * cos(a) - dy * sin(a)).toFloat() + e.width / 2
        val ly = (dx * sin(a) + dy * cos(a)).toFloat() + e.height / 2
        return lx >= -slop && lx <= e.width - ROOM * e.width && ly >= -slop && ly <= StickyMeasure.pad(e) + StickyMeasure.reference(e)
    }

    /** The reference's box on an open note, in region coordinates (around it, if the note is turned). */
    fun referenceBox(e: StickyElement): LinkBox {
        val pad = StickyMeasure.pad(e)
        val a = Math.toRadians(e.rotation.toDouble())
        val c = cos(a).toFloat()
        val s = sin(a).toFloat()
        val l = -e.width / 2 + pad
        val r = e.width / 2 - ROOM * e.width
        val t = -e.height / 2 + pad * 0.8f
        val b = -e.height / 2 + pad + StickyMeasure.reference(e) * 0.85f
        val xs = listOf(l to t, r to t, r to b, l to b).map { (x, y) -> e.cx + x * c - y * s to e.cy + x * s + y * c }
        return LinkBox(xs.minOf { it.first }, xs.minOf { it.second }, xs.maxOf { it.first }, xs.maxOf { it.second })
    }

    /** Kept free at the right of the reference for the fold button, as a part of the note's width. */
    private const val ROOM = 0.13f

    // ---- Drawing -----------------------------------------------------------------------------

    private val text = TextPaint(Paint.ANTI_ALIAS_FLAG)

    /** The reference of a note [e], with the note's top-left corner at 0,0. */
    fun drawReference(canvas: Canvas, e: StickyElement) {
        val link = e.link ?: return
        val pad = StickyMeasure.pad(e)
        val size = e.width * StickyMeasure.REFERENCE_FONT
        text.color = (e.textArgb and 0xFFFFFF) or (0xB8 shl 24)
        text.textSize = size
        val bar = size * 0.22f
        val left = pad + size * 0.55f
        val line = pad + size
        // A bar like beside a quotation, then the page and the words.
        text.style = Paint.Style.FILL
        canvas.drawRoundRect(pad, pad + size * 0.08f, pad + bar, pad + size * 1.2f, bar / 2, bar / 2, text)
        val shown = TextUtils.ellipsize(label(link, link.page), text, e.width * (1 - ROOM) - left, TextUtils.TruncateAt.END)
        canvas.drawText(shown, 0, shown.length, left, line, text)
    }

    private val linePaint = Paint(Paint.ANTI_ALIAS_FLAG)

    /** A note's colour strong enough for a thin line, on light or [dark] paper. */
    fun lineColor(fillArgb: Int, dark: Boolean): Int {
        val hsv = FloatArray(3)
        Color.colorToHSV(fillArgb or (0xFF shl 24), hsv)
        if (hsv[1] > 0.06f) hsv[1] = max(hsv[1], if (dark) 0.5f else 0.75f)
        hsv[2] = if (dark) 0.95f else 0.78f
        return Color.HSVToColor(hsv)
    }

    /** Keeps the lines of passages off the notes in [elements] that lie on them. [m]: region → output. */
    fun clipOutNotes(canvas: Canvas, m: Matrix, elements: List<Element>) {
        for (e in elements) {
            if (e !is StickyElement) continue
            val r = RectF(e.cx - e.width / 2, e.cy - e.height / 2, e.cx + e.width / 2, e.cy + e.height / 2)
            if (e.rotation == 0f) { m.mapRect(r); canvas.clipOutRect(r); continue }
            val path = Path().apply { addRect(r, Path.Direction.CW) }
            path.transform(Matrix().apply { setRotate(e.rotation, e.cx, e.cy); postConcat(m) })
            canvas.clipOutPath(path)
        }
    }

    /** The line under a passage (a frame around an area), in region coordinates. [m]: region → output. */
    fun drawPassage(canvas: Canvas, m: Matrix, link: PassageLink, fillArgb: Int, dark: Boolean, minWidth: Float = 0f) {
        val values = FloatArray(9).also(m::getValues)
        val scale = abs(values[Matrix.MSCALE_X])
        linePaint.color = lineColor(fillArgb, dark)
        linePaint.strokeWidth = max(LINE * scale, minWidth)
        linePaint.strokeCap = Paint.Cap.ROUND
        val r = RectF()
        for (b in link.boxes) {
            r.set(b.left, b.top, b.right, b.bottom)
            m.mapRect(r)
            if (link.text.isEmpty()) {
                linePaint.style = Paint.Style.STROKE
                canvas.drawRoundRect(r, 3 * scale, 3 * scale, linePaint)
            } else {
                linePaint.style = Paint.Style.FILL
                val y = r.bottom + linePaint.strokeWidth / 2
                canvas.drawLine(r.left, y, r.right, y, linePaint)
            }
        }
    }

    /** How thick the line is, in points. */
    private const val LINE = 1.4f
}
