package io.github.parthkinkar.openink.canvas

import io.github.parthkinkar.openink.model.PageStyle
import io.github.parthkinkar.openink.model.PageTemplate
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Where everything on a template page goes, in page points: pure geometry, no Android types
 * (unit-tested). [PagePainter] draws the result in the style's colours and line width. The basic
 * patterns (ruled, grid, dotted) are drawn by [PagePainter] itself.
 */
object Templates {

    enum class Tone { LINE, GRID, ACCENT }

    class Line(val x1: Float, val y1: Float, val x2: Float, val y2: Float, val tone: Tone)
    /** Printed text; [y] is its baseline. [align]: -1 starts at [x], 0 is centred on it, 1 ends there. */
    class Label(val text: String, val x: Float, val y: Float, val size: Float, val align: Int = -1, val bold: Boolean = false)
    class Circle(val cx: Float, val cy: Float, val r: Float, val tone: Tone)
    /** Part of a circle; angles in degrees, clockwise from 3 o'clock as in Android. */
    class Arc(val cx: Float, val cy: Float, val r: Float, val start: Float, val sweep: Float, val tone: Tone)
    /** A box with rounded corners, such as a tick box. */
    class Box(val left: Float, val top: Float, val right: Float, val bottom: Float, val radius: Float, val tone: Tone)

    class Sheet {
        val lines = ArrayList<Line>()
        val labels = ArrayList<Label>()
        val circles = ArrayList<Circle>()
        val arcs = ArrayList<Arc>()
        val boxes = ArrayList<Box>()
        /** Dots as x, y, x, y, … */
        val dots = ArrayList<Float>()
        /** The lines of one tone as x1, y1, x2, y2, …: built once, drawn every frame. */
        val coordinates by lazy { lines.groupBy { it.tone }.mapValues { (_, l) -> coordinatesOf(l) } }
        val dotPoints by lazy { dots.toFloatArray() }
        /** Evenly spaced writing lines over the whole page, if it has them (Tidy up, insert space). */
        var guide: Tidy.Guide? = null
    }

    fun coordinatesOf(lines: List<Line>) = FloatArray(lines.size * 4) { i ->
        val line = lines[i / 4]
        when (i % 4) { 0 -> line.x1; 1 -> line.y1; 2 -> line.x2; else -> line.y2 }
    }

    /** What decides the geometry: everything in a style but its colours and line width. */
    private data class Key(
        val template: PageTemplate, val width: Float, val height: Float, val density: Int,
        val fill: PageTemplate, val mirrored: Boolean, val mondayFirst: Boolean,
    )

    /** The last few layouts: pages are drawn many times a second while scrolling. */
    private val cache = object : LinkedHashMap<Key, Sheet>(32, 0.75f, true) {
        override fun removeEldestEntry(eldest: Map.Entry<Key, Sheet>) = size > 40
    }

    /** The layout of a page with [style], or null for a template PagePainter draws itself. */
    fun sheet(style: PageStyle): Sheet? {
        if (style.template.plain == style.template) return null
        val key = Key(style.template, style.width, style.height, style.density, style.fill, style.mirrored, style.mondayFirst)
        synchronized(cache) { cache[key] }?.let { return it }
        return Builder(style).build().also { synchronized(cache) { cache[key] = it } }
    }

    private const val RULED = 24f
    private const val GRID = 18f
    private const val ISOMETRIC = 20f
    private val DAYS = listOf("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")

    /** Day names in the week's order. */
    fun days(mondayFirst: Boolean) = if (mondayFirst) DAYS else listOf(DAYS.last()) + DAYS.dropLast(1)

    /** Distance between parallel lines of isometric paper. */
    fun isometricSpacing(style: PageStyle) = style.spacing(ISOMETRIC)

    /**
     * Isometric lines (upright, and 30 degrees up and down) over an area, with [s] points between
     * the crossings on an upright line. All cross at the same points, wherever the area starts.
     */
    fun isometric(left: Float, top: Float, right: Float, bottom: Float, s: Float): List<Line> {
        val out = ArrayList<Line>()
        val column = s * sqrt(3f) / 2
        var k = ceil(left / column).toInt()
        while (k * column < right) { out += Line(k * column, top, k * column, bottom, Tone.GRID); k++ }
        val slope = 1 / sqrt(3f)
        for (m in floatArrayOf(slope, -slope)) {
            // y = m·x + n·s: every n whose line can touch the area.
            val low = top - max(m * left, m * right)
            val high = bottom - min(m * left, m * right)
            var n = ceil(low / s).toInt()
            while (n * s < high) { clip(m, n * s, left, top, right, bottom)?.let { out += it }; n++ }
        }
        return out
    }

    /** The part of y = [m]·x + [c] inside a rectangle. */
    private fun clip(m: Float, c: Float, left: Float, top: Float, right: Float, bottom: Float): Line? {
        val a = (top - c) / m
        val b = (bottom - c) / m
        val x1 = max(left, min(a, b))
        val x2 = min(right, max(a, b))
        return if (x1 >= x2) null else Line(x1, m * x1 + c, x2, m * x2 + c, Tone.GRID)
    }

    private class Builder(private val style: PageStyle) {
        val out = Sheet()
        val w = style.width
        val h = style.height
        /** Headings and margins grow and shrink with the paper (1 on A4); line spacing doesn't. */
        val u = min(min(w, h) / 595f, max(w, h) / 842f)
        val m = 36 * u
        val gap = style.spacing(RULED)
        val wide = w > h

        fun build(): Sheet {
            when (style.template) {
                PageTemplate.LEGAL -> legal()
                PageTemplate.TWO_COLUMNS -> twoColumns()
                PageTemplate.CORNELL -> cornell()
                PageTemplate.VOCABULARY -> vocabulary()
                PageTemplate.READING -> reading()
                PageTemplate.HANDWRITING -> handwriting()
                PageTemplate.MEETING -> meeting()
                PageTemplate.TODO -> todo()
                PageTemplate.DAILY -> daily()
                PageTemplate.WEEKLY -> weekly()
                PageTemplate.MONTHLY -> monthly()
                PageTemplate.MUSIC -> music()
                PageTemplate.ISOMETRIC -> out.lines += isometric(0f, 0f, w, h, isometricSpacing(style))
                PageTemplate.SMITH -> smith()
                PageTemplate.BLANK, PageTemplate.RULED, PageTemplate.GRID, PageTemplate.DOTTED -> Unit
            }
            return out
        }

        // ---- Pieces ----

        fun across(x1: Float, x2: Float, y: Float, tone: Tone = Tone.LINE) { out.lines += Line(x1, y, x2, y, tone) }
        fun down(x: Float, y1: Float, y2: Float, tone: Tone = Tone.LINE) { out.lines += Line(x, y1, x, y2, tone) }
        fun label(text: String, x: Float, y: Float, size: Float = 9f, align: Int = -1, bold: Boolean = false) {
            out.labels += Label(text, x, y, size * u, align, bold)
        }

        /** Writing lines from [step] below [top] down to [bottom]; returns the last one's y ([top] if none fits). */
        fun rows(x1: Float, x2: Float, top: Float, bottom: Float, step: Float = gap, each: (Float) -> Unit = {}): Float {
            var y = top
            while (y + step <= bottom + 0.5f) {
                y += step
                across(x1, x2, y)
                each(y)
            }
            return y
        }

        /** A name with a line to write on, up to [x2]. */
        fun field(name: String, x1: Float, x2: Float, y: Float) {
            label(name, x1, y)
            // The text's width is estimated: there is no font here. Inter is about half as wide as it is high.
            val from = x1 + (name.length * 0.56f * 9 + 6) * u
            if (from < x2) across(from, x2, y + 2 * u)
        }

        /** A section's heading with a coloured line under it; returns the line's y. Left out where a small page has no room. */
        fun heading(text: String, x1: Float, x2: Float, y: Float): Float {
            if (y + 16 * u > h - m) return h
            label(text, x1, y + 10 * u, 10f, bold = true)
            across(x1, x2, y + 16 * u, Tone.ACCENT)
            return y + 16 * u
        }

        /** Big title at the top left; returns where the content below it starts. */
        fun title(text: String): Float {
            label(text, m, m + 18 * u, 20f, bold = true)
            return m + 34 * u
        }

        /** A tick box sitting on the writing line [y]. */
        fun tick(x: Float, y: Float, step: Float = gap) {
            val s = min(step * 0.5f, 12 * u)
            out.boxes += Box(x, y - step / 2 - s / 2, x + s, y - step / 2 + s / 2, s * 0.22f, Tone.LINE)
        }

        val tickRoom get() = min(gap * 0.5f, 12 * u) + 8 * u

        fun fill(left: Float, top: Float, right: Float, bottom: Float) {
            when (style.fill) {
                PageTemplate.GRID -> {
                    val s = style.spacing(GRID)
                    var y = top + s
                    while (y <= bottom + 0.5f) { across(left, right, y, Tone.GRID); y += s }
                    var x = left + s
                    while (x < right) { down(x, top, bottom, Tone.GRID); x += s }
                }
                PageTemplate.DOTTED -> {
                    val s = style.spacing(GRID)
                    var y = top + s
                    while (y <= bottom + 0.5f) {
                        var x = left + s
                        while (x < right) { out.dots += x; out.dots += y; x += s }
                        y += s
                    }
                }
                PageTemplate.BLANK -> Unit
                else -> { var y = top + gap; while (y <= bottom + 0.5f) { across(left, right, y); y += gap } }
            }
        }

        fun fillStep() = when (style.fill) {
            PageTemplate.GRID, PageTemplate.DOTTED -> style.spacing(GRID)
            else -> gap
        }

        /** Evenly spaced lines from [step] below [top]; the last one above [bottom]. */
        fun guide(top: Float, bottom: Float, step: Float) {
            val n = floor((bottom - top) / step).toInt()
            if (n >= 1) out.guide = Tidy.Guide(top + step, step, top + n * step)
        }

        // ---- Columns ----

        fun legal() {
            val top = 72f * u
            val last = rows(0f, w, top - gap, h - 24 * u)
            guide(top - gap, last, gap)
            val x = 90 * u
            down(x, 0f, h, Tone.ACCENT)
            down(x + 3 * u, 0f, h, Tone.ACCENT)
        }

        fun twoColumns() {
            val top = 60 * u
            val bottom = top + floor((h - 24 * u - top) / fillStep()) * fillStep()
            fill(0f, top, w, bottom)
            across(0f, w, top, Tone.ACCENT)
            down(w / 2, top, bottom, Tone.ACCENT)
            across(0f, w, bottom, Tone.ACCENT)
            if (style.fill == PageTemplate.RULED || style.fill == PageTemplate.GRID) guide(top, bottom, fillStep())
        }

        fun cornell() {
            val step = fillStep()
            val top = 72 * u
            val bottom = top + floor((h - 24 * u - top) / step) * step
            // The dividers sit on the pattern, so no line runs right next to another.
            val summary = top + max(1f, floor((bottom - top) * 0.8f / step)) * step
            var cue = w * 0.3f
            if (style.fill == PageTemplate.GRID || style.fill == PageTemplate.DOTTED) cue = max(1f, floor(cue / step)) * step
            if (style.mirrored) {
                cue = w - cue
                if (style.fill == PageTemplate.GRID || style.fill == PageTemplate.DOTTED) cue = floor(cue / step) * step
            }
            fill(0f, top, w, bottom)
            across(0f, w, top, Tone.ACCENT)
            down(cue, top, summary, Tone.ACCENT)
            across(0f, w, summary, Tone.ACCENT)
            if (style.fill == PageTemplate.RULED || style.fill == PageTemplate.GRID) guide(top, bottom, step)
        }

        // ---- Study and work ----

        fun vocabulary() {
            val top = title("Vocabulary")
            field("Topic", w * 0.42f, w * 0.72f, m + 16 * u)
            field("Date", w * 0.75f, w - m, m + 16 * u)
            val inner = w - 2 * m
            val x1 = m + inner * 0.26f
            val x2 = m + inner * 0.6f
            label("Word", m, top + 12 * u, 10f, bold = true)
            label("Meaning", x1 + 8 * u, top + 12 * u, 10f, bold = true)
            label("Example", x2 + 8 * u, top + 12 * u, 10f, bold = true)
            val head = top + 20 * u
            across(m, w - m, head, Tone.ACCENT)
            val step = gap * 1.25f
            val last = rows(m, w - m, head, h - m, step)
            down(x1, head, last, Tone.ACCENT)
            down(x2, head, last, Tone.ACCENT)
            guide(head, last, step)
        }

        fun reading() {
            var y = title("Reading notes") + 14 * u
            val mid = w * 0.62f
            field("Title", m, mid - 12 * u, y)
            field("Date", mid, w - m, y)
            y += 24 * u
            field("Author", m, mid - 12 * u, y)
            label("Rating", mid, y)
            val r = 6 * u
            for (i in 0 until 5) star(mid + 52 * u + i * r * 2.6f, y - 3 * u, r)
            y += 24 * u
            val room = h - m - y
            val a = heading("Summary", m, w - m, y)
            rows(m, w - m, a, y + room * 0.3f)
            val y2 = y + room * 0.3f + 12 * u
            val b = heading("Key ideas", m, w - m, y2)
            rows(m, w - m, b, y + room * 0.66f)
            val y3 = y + room * 0.66f + 12 * u
            val half = w / 2
            rows(m, half - 10 * u, heading("Quotes", m, half - 10 * u, y3), h - m)
            rows(half + 10 * u, w - m, heading("Questions", half + 10 * u, w - m, y3), h - m)
        }

        fun star(cx: Float, cy: Float, r: Float) {
            fun p(i: Int): Pair<Float, Float> {
                val a = -PI / 2 + i * PI / 5
                val d = if (i % 2 == 0) r else r * 0.45f
                return cx + d * cos(a).toFloat() to cy + d * sin(a).toFloat()
            }
            for (i in 0 until 10) { val (x1, y1) = p(i); val (x2, y2) = p(i + 1); out.lines += Line(x1, y1, x2, y2, Tone.LINE) }
        }

        /** Four-line rows: tops of tall letters, dashed middle, the line to write on, tails. */
        fun handwriting() {
            val part = gap * 0.48f
            val row = part * 4.7f
            var top = m
            val first = top + 2 * part
            var last = first
            while (top + 3 * part <= h - m + 0.5f) {
                across(m, w - m, top)
                var x = m
                while (x < w - m) { across(x, min(x + 5f, w - m), top + part); x += 9f }
                across(m, w - m, top + 2 * part, Tone.ACCENT)
                across(m, w - m, top + 3 * part)
                last = top + 2 * part
                top += row
            }
            out.guide = Tidy.Guide(first, row, last)
        }

        fun meeting() {
            var y = title("Meeting") + 14 * u
            val mid = w * 0.62f
            field("Topic", m, mid - 12 * u, y)
            field("Date", mid, w - m, y)
            y += 24 * u
            field("People", m, mid - 12 * u, y)
            field("Place", mid, w - m, y)
            y += 24 * u
            val room = h - m - y
            rows(m, w - m, heading("Agenda", m, w - m, y), y + room * 0.2f)
            val y2 = y + room * 0.2f + 12 * u
            rows(m, w - m, heading("Notes", m, w - m, y2), y + room * 0.68f)
            val y3 = y + room * 0.68f + 12 * u
            val who = w - m - (w - 2 * m) * 0.4f
            val due = w - m - (w - 2 * m) * 0.18f
            val a = heading("Action items", m, w - m, y3)
            label("Who", who + 6 * u, y3 + 10 * u)
            label("Due", due + 6 * u, y3 + 10 * u)
            val last = rows(m, w - m, a, h - m) { tick(m, it) }
            down(who, a, last)
            down(due, a, last)
        }

        fun todo() {
            val top = title("To do")
            field("Date", w * 0.7f, w - m, m + 16 * u)
            across(m, w - m, top, Tone.ACCENT)
            val last = rows(m + tickRoom, w - m, top, h - m) { tick(m, it) }
            guide(top, last, gap)
        }

        // ---- Planners ----

        fun daily() {
            val top = title("Daily plan") + 6 * u
            field("Date", w * 0.36f, w * 0.6f, m + 16 * u)
            // The week's days as small circles to mark.
            val r = 8 * u
            days(style.mondayFirst).forEachIndexed { i, day ->
                val x = w - m - r - (6 - i) * r * 2.5f
                out.circles += Circle(x, m + 13 * u, r, Tone.LINE)
                label(day.take(1), x, m + 16 * u, 8f, align = 0)
            }
            val split = m + (w - 2 * m) * 0.42f
            val a = heading("Schedule", m, split - 10 * u, top)
            val hours = 6..22
            val step = (h - m - a) / hours.count()
            hours.forEachIndexed { i, hour ->
                val y = a + step * (i + 1)
                label("$hour:00", m + 24 * u, y - step + 11 * u, 8f, align = 1)
                across(m + 30 * u, split - 10 * u, y)
            }
            val x = split + 10 * u
            val room = h - m - top
            rows(x + tickRoom, w - m, heading("Most important", x, w - m, top), min(h - m, top + 16 * u + 3 * gap)) { tick(x, it) }
            val y2 = top + 16 * u + 3 * gap + 14 * u
            val y3 = max(y2 + 16 * u + 2 * gap, top + room * 0.66f)
            rows(x + tickRoom, w - m, heading("To do", x, w - m, y2), min(h - m, y3 - 10 * u)) { tick(x, it) }
            rows(x, w - m, heading("Notes", x, w - m, y3), h - m)
        }

        fun weekly() {
            val top = title("Weekly plan") + 6 * u
            field("Week of", w * 0.62f, w - m, m + 16 * u)
            val columns = if (wide) 4 else 2
            val lines = 8 / columns
            val between = 14 * u
            val cw = (w - 2 * m - between * (columns - 1)) / columns
            val ch = (h - m - top - between * (lines - 1)) / lines
            (days(style.mondayFirst) + "Notes").forEachIndexed { i, name ->
                val x = m + (i % columns) * (cw + between)
                val y = top + (i / columns) * (ch + between)
                rows(x, x + cw, heading(name, x, x + cw, y), y + ch)
            }
        }

        fun monthly() {
            val top = title("Monthly plan") + 6 * u
            field("Month", w * 0.62f, w - m, m + 16 * u)
            // Upright: notes under the calendar. Sideways: next to it.
            val right = if (wide) m + (w - 2 * m) * 0.74f else w - m
            val bottom = if (wide) h - m else top + (h - m - top) * 0.7f
            val cw = (right - m) / 7
            days(style.mondayFirst).forEachIndexed { i, day -> label(day.take(3), m + cw * (i + 0.5f), top + 10 * u, 9f, align = 0, bold = true) }
            val a = top + 16 * u
            val ch = (bottom - a) / 6
            across(m, right, a, Tone.ACCENT)
            for (i in 1..6) across(m, right, a + ch * i)
            for (i in 0..7) down(m + cw * i, a, bottom)
            if (wide) rows(right + 16 * u, w - m, heading("Notes", right + 16 * u, w - m, top), h - m)
            else rows(m, w - m, heading("Notes", m, w - m, bottom + 14 * u), h - m)
        }

        // ---- Special paper ----

        fun music() {
            val s = style.spacing(7f)
            val staff = 4 * s
            val pitch = staff * 2.3f
            val top = m * 1.4f
            val n = max(1, floor((h - top - m - staff) / pitch).toInt() + 1)
            for (i in 0 until n) {
                val y = top + i * pitch
                for (k in 0..4) across(m, w - m, y + k * s)
                down(m, y, y + staff)
                down(w - m, y, y + staff)
            }
        }

        /** Smith chart: circles of constant resistance and arcs of constant reactance, both divided by the line's impedance. */
        fun smith() {
            val r = min(w, h) / 2 - m - 10 * u
            val cx = w / 2
            // Upright pages have room for a name and a date above the chart.
            val fields = h - w > 90 * u
            val cy = if (fields) m + 60 * u + r else h / 2
            if (fields) {
                field("Name", m, w * 0.62f - 12 * u, m + 10 * u)
                field("Date", w * 0.62f, w - m, m + 10 * u)
            }
            /** The point for impedance [res] + j·[rea], in the chart's own coordinates (radius 1, y up). */
            fun point(res: Double, rea: Double): Pair<Double, Double> {
                val d = (res + 1) * (res + 1) + rea * rea
                return (res * res - 1 + rea * rea) / d to 2 * rea / d
            }
            /** Arc around ([ax], [ay]) between two points on it, on the side away from (1, 0), where all arcs meet. */
            fun arc(ax: Double, ay: Double, radius: Double, from: Pair<Double, Double>, to: Pair<Double, Double>, tone: Tone) {
                val meet = atan2(-ay, 1 - ax)
                fun turn(p: Pair<Double, Double>): Double {
                    var a = atan2(p.second - ay, p.first - ax) - meet
                    while (a < 0) a += 2 * PI
                    while (a >= 2 * PI) a -= 2 * PI
                    return a
                }
                val a = turn(from)
                val b = turn(to)
                // Android's angles run clockwise (y down).
                out.arcs += Arc(
                    cx + (ax * r).toFloat(), cy - (ay * r).toFloat(), (radius * r).toFloat(),
                    Math.toDegrees(-(meet + max(a, b))).toFloat(), Math.toDegrees(abs(a - b)).toFloat(), tone,
                )
            }
            fun resistance(v: Double, reach: Double, tone: Tone) =
                arc(v / (v + 1), 0.0, 1 / (v + 1), point(v, reach), point(v, -reach), tone)
            fun reactance(x: Double, reach: Double, tone: Tone) {
                arc(1.0, 1 / x, 1 / x, point(0.0, x), point(reach, x), tone)
                arc(1.0, -1 / x, 1 / x, point(0.0, -x), point(reach, -x), tone)
            }
            // Fine lines stop early, before they crowd together on the right.
            for (v in doubleArrayOf(0.1, 0.3, 0.4, 0.6, 0.7, 0.8, 0.9)) resistance(v, 2.0, Tone.GRID)
            for (v in doubleArrayOf(1.2, 1.4, 1.6, 1.8)) resistance(v, 2.0, Tone.GRID)
            for (v in doubleArrayOf(3.0, 4.0)) resistance(v, 5.0, Tone.GRID)
            for (v in doubleArrayOf(0.1, 0.3, 0.4, 0.6, 0.7, 0.8, 0.9, 1.2, 1.4, 1.6, 1.8)) reactance(v, 2.0, Tone.GRID)
            for (v in doubleArrayOf(3.0, 4.0)) reactance(v, 5.0, Tone.GRID)
            for (v in doubleArrayOf(0.2, 0.5, 2.0, 5.0)) { resistance(v, 20.0, Tone.LINE); reactance(v, 20.0, Tone.LINE) }
            for (v in doubleArrayOf(10.0)) { resistance(v, 50.0, Tone.LINE); reactance(v, 50.0, Tone.LINE) }
            resistance(1.0, 50.0, Tone.ACCENT)
            reactance(1.0, 50.0, Tone.LINE)
            out.circles += Circle(cx, cy, r, Tone.ACCENT)
            across(cx - r, cx + r, cy, Tone.ACCENT)
            // Angle marks of the reflection coefficient around the rim.
            for (deg in 0 until 360 step 10) {
                val a = Math.toRadians(deg.toDouble())
                val c = cos(a).toFloat()
                val s = -sin(a).toFloat()
                val long = if (deg % 30 == 0) 7 * u else 4 * u
                out.lines += Line(cx + c * r, cy + s * r, cx + c * (r + long), cy + s * (r + long), Tone.LINE)
                if (deg % 30 == 0) label("${if (deg > 180) deg - 360 else deg}°", cx + c * (r + 17 * u), cy + s * (r + 17 * u) + 2.5f * u, 7f, align = 0)
            }
            for (v in doubleArrayOf(0.2, 0.5, 1.0, 2.0, 5.0)) {
                val name = if (v < 1) "$v" else "${v.toInt()}"
                val (x, _) = point(v, 0.0)
                label(name, cx + (x * r).toFloat() + 2 * u, cy - 3 * u, 7f)
                val (px, py) = point(0.0, v)
                val at = 0.94f * r
                label(name, cx + (px * at).toFloat(), cy - (py * at).toFloat() + 2.5f * u, 7f, align = 0)
                label("-$name", cx + (px * at).toFloat(), cy + (py * at).toFloat() + 2.5f * u, 7f, align = 0)
            }
        }
    }
}
