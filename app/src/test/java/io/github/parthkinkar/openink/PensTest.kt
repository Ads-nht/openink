package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.FavouritePen
import io.github.parthkinkar.openink.canvas.LineStyle
import io.github.parthkinkar.openink.canvas.NibAngle
import io.github.parthkinkar.openink.canvas.PenPressure
import io.github.parthkinkar.openink.canvas.PenSpec
import io.github.parthkinkar.openink.canvas.PenType
import io.github.parthkinkar.openink.canvas.WidthPresets
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PensTest {
    /** Saved in page files: changing one would turn everybody's writing into another pen. */
    @Test fun savedKeysNeverChange() {
        assertEquals(listOf("pen", "fountain", "calligraphy", "brush"), PenType.entries.map { it.key })
        assertEquals("calligraphy-45", NibAngle.key(45))
        assertEquals("calligraphy-170", NibAngle.key(-10))
    }

    @Test fun nibAngleComesBackFromItsKey() {
        for (a in 0 until 180) assertEquals(a, NibAngle.ofKey(NibAngle.key(a)))
        assertEquals(NibAngle.DEFAULT, NibAngle.ofKey("calligraphy"))
        for (key in listOf("pen", "pen-even", "fountain", "brush", "highlighter", "")) assertNull(NibAngle.ofKey(key))
    }

    @Test fun nibIsMirroredWithItsWriting() {
        assertEquals(135, NibAngle.mirrored(45))
        assertEquals(0, NibAngle.mirrored(0))
        assertEquals(90, NibAngle.mirrored(90))
        for (a in 0 until 180) assertEquals(a, NibAngle.mirrored(NibAngle.mirrored(a)))
    }

    @Test fun nibTurnsWithItsWriting() {
        assertEquals(45, NibAngle.turned(45, 0f))
        assertEquals(135, NibAngle.turned(45, 90f)) // a quarter turn clockwise: 45 - 90 = -45, the same nib as 135
        assertEquals(135, NibAngle.turned(45, -90f))
        assertEquals(45, NibAngle.turned(45, 180f))
        assertEquals(30, NibAngle.turned(45, 15f))
        assertEquals(5, NibAngle.turned(175, -10f))
    }

    @Test fun changingThePenKeepsTheLook() {
        val w = PenType.BRUSH.widthFrom(PenType.BALLPOINT, 1.35f)
        assertEquals(4.5f, w, 0.001f)
        assertEquals(1.35f, PenType.BALLPOINT.widthFrom(PenType.BRUSH, w), 0.001f)
    }

    @Test fun favouriteWidthLeavesTheCirclesAlone() {
        val p = WidthPresets(listOf(1f, 1.6f, 2.6f), 1)
        val used = p.use(3f)
        assertEquals(p.values, used.values)
        assertEquals(3f, used.current)
        assertEquals(-1, used.shown)
        assertEquals(p.values, used.withCurrent(3.4f).values)
        assertEquals(3.4f, used.withCurrent(3.4f).current)
        assertEquals(1f, used.pick(0).current)
        assertEquals(0, used.pick(0).shown)
        assertEquals(2, p.use(2.6f).shown) // a circle's own width picks the circle
        assertEquals(listOf(1f, 2f, 2.6f), p.withCurrent(2f).values)
    }

    @Test fun favouritesAreSavedOnceAndLimited() {
        val fountain = FavouritePen(PenType.FOUNTAIN, 0xFF0000, 1.2f, LineStyle.DASHED, 90)
        var list = FavouritePen.add(emptyList(), fountain)
        // Dashes and the nib don't belong to a fountain pen, so this is the same pen.
        list = FavouritePen.add(list, fountain.copy(lineStyle = LineStyle.SOLID, nibAngle = 10))
        assertEquals(1, list.size)
        list = FavouritePen.add(list, FavouritePen(PenType.CALLIGRAPHY, 1, 4f, nibAngle = 45))
        list = FavouritePen.add(list, FavouritePen(PenType.CALLIGRAPHY, 1, 4f, nibAngle = 90))
        assertEquals(3, list.size)
        repeat(9) { list = FavouritePen.add(list, FavouritePen(PenType.BRUSH, it, 5f)) }
        assertEquals(FavouritePen.MAX, list.size)
    }

    @Test fun favouritesSurviveSaving() {
        val list = listOf(
            FavouritePen(PenType.BALLPOINT, 0xFF112233.toInt(), 1.35f, LineStyle.DOTTED),
            FavouritePen(PenType.CALLIGRAPHY, -1, 4.2f, nibAngle = 135),
            FavouritePen(PenType.BRUSH, -1, 4.5f, pressure = 9),
        )
        assertEquals(list, FavouritePen.fromJson(JSONArray(FavouritePen.toJson(list).toString())))
        assertTrue(FavouritePen.fromJson(null).isEmpty())
        val odd = JSONArray("""[{"pen":"QUILL","color":1},{"pen":"BRUSH"},7,{"pen":"BRUSH","color":5,"width":999}]""")
        assertEquals(listOf(FavouritePen(PenType.BRUSH, 5, 40f)), FavouritePen.fromJson(odd))
    }

    /** What released versions (up to 2.18.0) saved must still read as the same ink. */
    @Test fun releasedKeysKeepTheirInk() {
        val released = mapOf(
            "pen" to PenSpec(), "pen-dashed" to PenSpec(lineStyle = LineStyle.DASHED),
            "pen-longdash" to PenSpec(lineStyle = LineStyle.LONG_DASH), "pen-dotted" to PenSpec(lineStyle = LineStyle.DOTTED),
            "pen-even" to PenSpec(pressure = 0), "pen-dashed-even" to PenSpec(lineStyle = LineStyle.DASHED, pressure = 0),
            "pen-longdash-even" to PenSpec(lineStyle = LineStyle.LONG_DASH, pressure = 0),
            "pen-dotted-even" to PenSpec(lineStyle = LineStyle.DOTTED, pressure = 0),
        )
        for ((key, spec) in released) { assertEquals(key, spec.key); assertEquals(spec, PenSpec.ofKey(key)) }
        assertEquals(PenPressure.Range(0f, 1f, 0.3f, 1.5f), PenPressure.range(PenType.BALLPOINT, PenPressure.NORMAL))
    }

    @Test fun everyPenComesBackFromItsKey() {
        val keys = mutableSetOf<String>()
        for (type in PenType.entries) for (style in LineStyle.entries) for (level in 0..PenPressure.MAX) for (nib in listOf(0, 45, 179)) {
            val spec = PenSpec(type, style, level, nib).clean()
            assertEquals(spec, PenSpec.ofKey(spec.key))
            keys += spec.key
        }
        assertEquals((4 + 1 + 3 + 1) * 11, keys.size)
        for (odd in listOf("", "quill", "quill-p3", "pen-p", "-p5")) assertEquals(PenSpec(), PenSpec.ofKey(odd))
        assertEquals(PenPressure.MAX, PenSpec.ofKey("brush-p99").pressure)
    }

    @Test fun moreSensitiveMeansMoreDifference() {
        for (type in PenType.entries) {
            assertNull(PenPressure.range(type, 0))
            // Width at a pressure, on a straight curve: harder is never thinner, and each level spreads light and firm further apart.
            fun width(level: Int, p: Float) = PenPressure.range(type, level)!!.let { r -> r.thin + (r.thick - r.thin) * ((p - r.from) / (r.to - r.from)).coerceIn(0f, 1f) }
            var before = 0f
            for (level in 1..PenPressure.MAX) {
                val spread = width(level, 0.6f) - width(level, 0.2f)
                assertTrue("$type $level", spread > before)
                before = spread
            }
        }
    }
}
