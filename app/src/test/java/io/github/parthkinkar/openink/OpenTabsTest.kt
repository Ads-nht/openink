package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.storage.OpenTabs
import io.github.parthkinkar.openink.storage.Tabs
import io.github.parthkinkar.openink.ui.ReadyNotebook
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Tabs: which are open, which closes, which comes next. */
class OpenTabsTest {
    private fun tabs(vararg ids: String) = ids.fold(Tabs()) { t, id -> t.opened(id) }

    @Test fun anOpenNotebookKeepsItsPlace() {
        val t = tabs("a", "b", "c").opened("a")
        assertEquals(listOf("a", "b", "c"), t.ids)
        assertEquals(listOf("a", "c", "b"), t.used)
    }

    @Test fun theEleventhClosesTheOneUnusedLongest() {
        val ten = tabs(*Array(10) { "$it" }).opened("0")
        val t = ten.opened("new")
        assertEquals(10, t.ids.size)
        assertFalse("1" in t.ids)
        assertEquals("0", t.ids.first())
        assertEquals("new", t.ids.last())
        assertEquals(t.ids.toSet(), t.used.toSet())
    }

    @Test fun closingShowsTheOneUsedBefore() {
        val t = tabs("a", "b", "c").opened("a")
        assertEquals("c", t.after("a"))
        assertEquals(listOf("b", "c"), t.closed(listOf("a")).ids)
        assertNull(tabs("a").after("a"))
        assertEquals(listOf("b"), t.onlyKept("b").ids)
        assertEquals(listOf("b"), t.onlyKept("b").used)
        assertEquals(t, t.closed(listOf("gone")))
    }

    @Test fun dragging() {
        val t = tabs("a", "b", "c")
        assertEquals(listOf("b", "c", "a"), t.moved("a", 2).ids)
        assertEquals(listOf("c", "a", "b"), t.moved("c", -3).ids)
        assertEquals(listOf("b", "c", "a"), t.moved("a", 99).ids)
        assertEquals(t.used, t.moved("a", 2).used)
        assertEquals(t, t.moved("x", 0))
    }

    @Test fun survivesARestart() {
        val file = File.createTempFile("tabs", ".json").apply { delete() }
        OpenTabs(file).apply { assertTrue(update { it.opened("a").opened("b") }); assertFalse(update { it.opened("b") }); save() }
        assertEquals(tabs("a", "b"), OpenTabs(file).state.value)
        assertEquals(Tabs(), Tabs.parse("broken"))
        // A list written halfway still has every tab in both.
        assertEquals(Tabs(listOf("a", "b"), listOf("b", "a")), Tabs.parse("""{"tabs":["a","b","a"],"used":["b","z"]}"""))
        file.delete()
    }

    @Test fun keepsANotebookReadyOnlyWithRoom() {
        val mb = 1024L * 1024
        assertTrue(ReadyNotebook.hasRoom(3000 * mb, 300 * mb))
        assertFalse(ReadyNotebook.hasRoom(700 * mb, 200 * mb))
    }
}
