package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.PassageLinks
import io.github.parthkinkar.openink.marks.MarkEntry
import io.github.parthkinkar.openink.marks.MarkKind
import io.github.parthkinkar.openink.marks.MarkList
import io.github.parthkinkar.openink.model.LinkBox
import io.github.parthkinkar.openink.model.PassageLink
import io.github.parthkinkar.openink.model.StickyElement
import io.github.parthkinkar.openink.storage.ElementCodec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** Sticky notes linked to a passage: the pure rules. */
class PassageLinksTest {
    private val link = PassageLink("page-1", listOf(LinkBox(50f, 100f, 300f, 114f), LinkBox(50f, 118f, 180f, 132f)), "The mitochondria\nis the powerhouse")
    private fun note(link: PassageLink? = this.link, rotation: Float = 0f) =
        StickyElement("n", 400f, 300f, 180f, 180f, rotation, "Exam!", 16f, 0xFF1B1B1F.toInt(), 0xFFFFE08A.toInt(), link = link)

    @Test fun labelHasPageAndQuoteOnOneLine() {
        assertEquals("p. 12 · “The mitochondria is the powerhouse”", PassageLinks.label(link, 12))
        assertEquals("“The mitochondria is the powerhouse”", PassageLinks.label(link, null))
        assertEquals("p. 3 · Marked area", PassageLinks.label(link.copy(text = ""), 3))
    }

    @Test fun linkIsSavedOpenAndFolded() {
        for (n in listOf(note(), note().fold(), note(null))) {
            val back = ElementCodec.decode(ElementCodec.encode(listOf(n))).single() as StickyElement
            assertEquals(n.link, back.link)
            assertEquals(n.folded, back.folded)
        }
        // The number shown while drawing isn't kept: pages can move.
        val back = ElementCodec.decode(ElementCodec.encode(listOf(note(link.copy(page = 7))))).single() as StickyElement
        assertNull(back.link!!.page)
    }

    @Test fun movingOrFoldingTheNoteKeepsItsPassage() {
        assertEquals(link, note().placed(10f, 20f, 300f, 300f, 45f).link)
        assertEquals(link, note().fold().opened().link)
    }

    @Test fun duplicatedPageLinksToItself() {
        assertEquals("copy", (PassageLinks.moved(note(), "page-1", "copy") as StickyElement).link!!.region)
        val elsewhere = note(link.copy(region = "page-9"))
        assertSame(elsewhere, PassageLinks.moved(elsewhere, "page-1", "copy"))
    }

    private val page = LinkBox(0f, 0f, 595f, 842f)

    @Test fun newNoteNeverCoversItsPassage() {
        val passages = listOf(
            LinkBox(50f, 100f, 300f, 130f), LinkBox(300f, 100f, 560f, 130f), LinkBox(40f, 100f, 560f, 200f),
            LinkBox(40f, 700f, 560f, 830f), LinkBox(500f, 5f, 590f, 20f), LinkBox(2f, 820f, 60f, 840f),
        )
        for (p in passages) {
            val (l, t) = PassageLinks.place(p, page, page, 180f, 180f)
            val box = LinkBox(l, t, l + 180f, t + 180f)
            assertFalse("$p", box.meets(p))
            assertTrue("$p", l >= 0 && t >= 0 && box.right <= 595.5f && box.bottom <= 842.5f)
        }
    }

    @Test fun newNoteStaysInViewAndClearOfOthers() {
        val view = LinkBox(0f, 80f, 595f, 400f)
        val p = LinkBox(200f, 300f, 300f, 315f)
        val (l, t) = PassageLinks.place(p, page, view, 180f, 180f)
        assertTrue(t >= 80f && t + 180f <= 400.5f)
        val first = LinkBox(l, t, l + 180f, t + 180f)
        val (l2, t2) = PassageLinks.place(p, page, view, 180f, 180f, listOf(first))
        assertFalse(first.meets(LinkBox(l2, t2, l2 + 180f, t2 + 180f)))
        // A passage as big as the page still gets a note on the page.
        val (l3, t3) = PassageLinks.place(page, page, page, 180f, 180f)
        assertTrue(l3 in 0f..415f && t3 in 0f..662f)
    }

    @Test fun keyboardLeavesNoteAndPassageInView() {
        // Beside the passage: scrolls only until both reach the bars.
        assertEquals(400f, PassageLinks.keyboardScroll(600f, 500f, 500f, 100f, 900f, 260f), 0f)
        // Enough room without scrolling that far.
        assertEquals(50f, PassageLinks.keyboardScroll(50f, 500f, 500f, 100f, 900f, 260f), 0f)
        // Note far under its passage: being able to type comes first.
        assertEquals(700f, PassageLinks.keyboardScroll(900f, 800f, 150f, 100f, 900f, 260f), 0f)
        // Never the other way.
        assertEquals(0f, PassageLinks.keyboardScroll(200f, 50f, 50f, 100f, 900f, 260f), 0f)
    }

    @Test fun lineJoinsTheNearestPoints() {
        val a = LinkBox(0f, 0f, 10f, 10f)
        assertEquals(listOf(10f, 5f, 20f, 5f), PassageLinks.shortest(a, LinkBox(20f, 0f, 30f, 10f)).toList())
        assertEquals(listOf(0f, 10f, -5f, 20f), PassageLinks.shortest(a, LinkBox(-20f, 20f, -5f, 30f)).toList())
    }

    @Test fun listShowsAndFindsTheQuote() {
        val e = MarkEntry("n1", MarkKind.NOTE, 4, null, 0xFFE08A, "Exam!", 0, "The mitochondria\nis the powerhouse")
        assertEquals(1, MarkList.shown(listOf(e), emptySet(), emptySet(), "powerhouse exam", false).size)
        assertEquals(0, MarkList.shown(listOf(e), emptySet(), emptySet(), "nucleus", false).size)
        assertTrue(MarkList.summary("Bio", listOf(e), false).contains("- Note on \"The mitochondria / is the powerhouse\": Exam!"))
    }
}
