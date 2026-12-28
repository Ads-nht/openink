package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.PageRibbon
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PageRibbonTest {
    @Test fun besideThePageWhenThereIsRoom() {
        val s = PageRibbon.place(right = 800f, top = 100f, gap = 60f, viewWidth = 1000f, density = 2f)!!
        assertTrue(s.x > 800f && s.x + s.width < 1000f)
        assertTrue(s.y > 100f)
    }

    @Test fun inTheGapAboveWhenThePageFillsTheWidth() {
        for (right in listOf(1000f, 990f, 2400f)) {
            val s = PageRibbon.place(right, top = 300f, gap = 60f, viewWidth = 1000f, density = 2f)!!
            assertTrue(s.y >= 240f && s.y + s.height < 300f)
            assertTrue(s.x + s.width < 1000f)
        }
    }

    @Test fun shrinksWithTheGapAndGoesWhenTooSmall() {
        val s = PageRibbon.place(1000f, 300f, gap = 34f, viewWidth = 1000f, density = 2f)!!
        assertEquals(24f, s.height, 0.01f)
        assertNull(PageRibbon.place(1000f, 300f, gap = 20f, viewWidth = 1000f, density = 2f))
    }
}
