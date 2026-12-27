package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.Templates
import io.github.parthkinkar.openink.model.PageStyle
import io.github.parthkinkar.openink.model.PageTemplate
import io.github.parthkinkar.openink.model.PaperSize
import io.github.parthkinkar.openink.storage.PageStyleJson
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.math.sqrt

class TemplatesTest {

    private val laidOut = PageTemplate.entries.filter { it.plain != it }

    private fun sizes() = PaperSize.entries.flatMap { listOf(PageStyle(size = it), PageStyle(size = it, landscape = true)) } +
        listOf(142f to 1700f, 1700f to 142f, 142f to 142f, 1700f to 1700f).map { (w, h) -> PageStyle(size = PaperSize.CUSTOM, customWidth = w, customHeight = h) }

    @Test fun everythingStaysOnThePage() {
        for (t in laidOut) for (size in sizes()) for (density in listOf(1, 5, 10)) for (fill in PageTemplate.entries.take(4)) {
            if (fill != PageTemplate.RULED && !t.hasFill) continue
            val style = size.copy(template = t, density = density, fill = fill, mirrored = density == 5)
            val sheet = Templates.sheet(style)!!
            val name = "$t ${style.width}x${style.height} density $density $fill"
            fun inside(x: Float, y: Float) = assertTrue("$name: $x, $y", x >= -0.6f && y >= -0.6f && x <= style.width + 0.6f && y <= style.height + 0.6f)
            assertTrue(name, sheet.lines.isNotEmpty())
            sheet.lines.forEach { inside(it.x1, it.y1); inside(it.x2, it.y2) }
            sheet.labels.forEach { inside(it.x, it.y) }
            sheet.circles.forEach { inside(it.cx - it.r, it.cy - it.r); inside(it.cx + it.r, it.cy + it.r) }
            sheet.boxes.forEach { inside(it.left, it.top); inside(it.right, it.bottom) }
            for (i in sheet.dots.indices step 2) inside(sheet.dots[i], sheet.dots[i + 1])
            assertTrue("$name has ${sheet.lines.size} lines", sheet.lines.size < 20_000)
        }
    }

    @Test fun writingLinesAreTheOnesTidyUpGetsTold() {
        for (t in listOf(PageTemplate.LEGAL, PageTemplate.CORNELL, PageTemplate.TWO_COLUMNS, PageTemplate.VOCABULARY, PageTemplate.HANDWRITING, PageTemplate.TODO)) {
            val sheet = Templates.sheet(PageStyle(template = t))!!
            val g = sheet.guide
            assertNotNull("$t", g)
            var y = g!!.first
            while (y <= g.last + 0.01f) {
                assertTrue("$t: no line at $y", sheet.lines.any { abs(it.y1 - y) < 0.05f && abs(it.y2 - y) < 0.05f })
                y += g.spacing
            }
        }
        assertNull(Templates.sheet(PageStyle(template = PageTemplate.WEEKLY))!!.guide)
    }

    @Test fun cornellDividersLieOnThePattern() {
        for (mirrored in listOf(false, true)) {
            val s = Templates.sheet(PageStyle(template = PageTemplate.CORNELL, fill = PageTemplate.GRID, mirrored = mirrored))!!
            val divider = s.lines.first { it.tone == Templates.Tone.ACCENT && it.x1 == it.x2 }
            assertTrue(s.lines.any { it.tone == Templates.Tone.GRID && it.x1 == it.x2 && abs(it.x1 - divider.x1) < 0.05f })
            assertEquals(mirrored, divider.x1 > 595f / 2)
        }
    }

    @Test fun isometricLinesCrossAtTheSamePointsWhereverTheAreaStarts() {
        val s = 20f
        for ((x, y) in listOf(0f to 0f, -513f to 277f, 1024f to -900f)) {
            val lines = Templates.isometric(x, y, x + 512, y + 512, s)
            val upright = lines.filter { it.x1 == it.x2 }
            assertTrue(upright.size > 20)
            lines.filter { it.x1 != it.x2 }.forEach { l ->
                val m = (l.y2 - l.y1) / (l.x2 - l.x1)
                if (l.x2 - l.x1 > 20) assertEquals(1 / sqrt(3f), abs(m), 0.01f)
                // On the column k the crossing is at a multiple of s, or half a step off on odd columns.
                val k = Math.round(l.x1 / (s * sqrt(3f) / 2))
                val at = l.y1 + (if (m > 0) 1 else -1) / sqrt(3f) * (k * s * sqrt(3f) / 2 - l.x1)
                val steps = at / s - (if (k % 2 == 0) 0f else 0.5f)
                assertEquals(0f, abs(steps - Math.round(steps)), 0.02f)
            }
        }
    }

    @Test fun smithChartArcsStayInTheCircleAndMeetItWhereTheyShould() {
        val s = Templates.sheet(PageStyle(template = PageTemplate.SMITH))!!
        val rim = s.circles.single()
        assertTrue(s.arcs.size > 50)
        for (a in s.arcs) for (part in 0..20) {
            val angle = Math.toRadians((a.start + a.sweep * part / 20).toDouble())
            val x = a.cx + a.r * cos(angle)
            val y = a.cy + a.r * sin(angle)
            assertTrue(hypot(x - rim.cx, y - rim.cy) <= rim.r + 0.1)
        }
        // Reactance +1 starts at the top of the circle, and r = 1 goes through its middle.
        assertTrue(s.arcs.any { a ->
            listOf(a.start, a.start + a.sweep).any { d ->
                val angle = Math.toRadians(d.toDouble())
                hypot(a.cx + a.r * cos(angle) - rim.cx, a.cy + a.r * sin(angle) - (rim.cy - rim.r)) < 0.2
            }
        })
        val one = s.arcs.single { it.tone == Templates.Tone.ACCENT }
        assertEquals(rim.r / 2, one.r, 0.01f)
        assertEquals(rim.cx + rim.r / 2, one.cx, 0.01f)
    }

    @Test fun weekStartsWhereTheUserWants() {
        assertEquals("Monday", Templates.days(true).first())
        assertEquals("Sunday", Templates.days(false).first())
        assertEquals(7, Templates.days(false).toSet().size)
        val sunday = Templates.sheet(PageStyle(template = PageTemplate.WEEKLY, mondayFirst = false))!!.labels.map { it.text }
        assertTrue(sunday.indexOf("Sunday") < sunday.indexOf("Monday"))
    }

    @Test fun looksAreSavedAndPlainPagesStayTheSame() {
        val look = PageStyle(PageTemplate.CORNELL, PaperSize.CUSTOM, density = 7, customWidth = 500f, customHeight = 700f,
            lineArgb = 0xFF112233.toInt(), accentArgb = 0xFFEE0011.toInt(), fill = PageTemplate.DOTTED, mirrored = true, mondayFirst = false)
        val json = PageStyleJson.write(look, JSONObject())
        assertEquals(look, PageStyleJson.read(JSONObject(json.toString())))
        // Older versions only know the four basic ones.
        assertEquals("RULED", json.getString("template"))
        val old = PageStyleJson.write(PageStyle(PageTemplate.GRID), JSONObject())
        assertEquals(setOf("template", "size", "paper", "density", "lineWidth", "landscape"), old.keys().asSequence().toSet())
        for (t in PageTemplate.entries) assertTrue(t.plain.plain == t.plain && t.plain.group.ordinal == 0)
    }

    @Test fun ownSizesAreNotMistakenForPdfPages() {
        assertTrue(PageStyle(customWidth = 700f, customHeight = 400f).hasPdfSize)
        val own = PageStyle(size = PaperSize.CUSTOM, customWidth = 700f, customHeight = 400f)
        assertFalse(own.hasPdfSize)
        assertEquals(700f, own.width)
        assertEquals(595f, own.copy(template = PageTemplate.WEEKLY).onSizeOf(PageStyle()).width)
    }
}
