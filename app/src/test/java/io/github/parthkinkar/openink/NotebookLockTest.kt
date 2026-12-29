package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.lock.LockSession
import io.github.parthkinkar.openink.model.Folder
import io.github.parthkinkar.openink.model.NotebookMeta
import io.github.parthkinkar.openink.model.PageTemplate
import io.github.parthkinkar.openink.storage.LibraryRepository
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NotebookLockTest {
    private fun nb(id: String, folder: String? = null, of: String? = null) = NotebookMeta(id, id, folder, 1, 1, PageTemplate.BLANK, notesOf = of)
    private val lib = LibraryRepository.State(
        listOf(Folder("f", "f", null, 1), Folder("g", "g", "f", 1)),
        listOf(nb("a", "g"), nb("a-notes", of = "a"), nb("b")),
    )

    @Test fun lockCoversSideNotesOnly() {
        val s = lib.withLock("a", true)
        assertTrue(s.isLocked("a")); assertTrue(s.isLocked("a-notes")); assertFalse(s.isLocked("b"))
        assertFalse(s.isLocked("gone"))
    }

    @Test fun sideNotesMadeElsewhereAreLockedToo() {
        val s = lib.withLock("a", true).let { it.copy(notebooks = it.notebooks + nb("late", of = "a")) }
        assertTrue(s.isLocked("late"))
    }

    @Test fun sideNotesStayLockedWithoutTheirNotebook() {
        val s = lib.withLock("a", true).let { it.copy(notebooks = it.notebooks.filter { n -> n.id != "a" }) }
        assertTrue(s.isLocked("a-notes"))
        assertFalse(s.withLock("a-notes", false).isLocked("a-notes"))
    }

    @Test fun removingTheLockFromEitherFreesBoth() {
        for (id in listOf("a", "a-notes")) {
            val s = lib.withLock("a", true).withLock(id, false)
            assertFalse(s.isLocked("a")); assertFalse(s.isLocked("a-notes"))
        }
    }

    @Test fun lockedInsideNestedFoldersIsFound() {
        val s = lib.withLock("a", true)
        assertTrue(s.anyLocked(listOf("f"), emptyList()))
        assertTrue(s.anyLocked(emptyList(), listOf("a")))
        assertFalse(s.anyLocked(emptyList(), listOf("b")))
    }

    @Test fun lockIsSaved() {
        val s = LibraryRepository.parse(JSONObject(LibraryRepository.toJson(lib.withLock("a", true)).toString()))
        assertEquals(setOf("a", "a-notes"), s.notebooks.filter { it.locked }.map { it.id }.toSet())
        // A library written before locks existed.
        val old = LibraryRepository.toJson(lib).apply { getJSONArray("notebooks").getJSONObject(0).remove("locked") }
        assertFalse(LibraryRepository.parse(old).isLocked("a"))
    }

    private var clock = 1000L
    private val session = LockSession { clock }

    @Test fun startsLockedAndLocksOnLeaving() {
        assertFalse(session.unlocked.value)
        session.unlock(); assertTrue(session.unlocked.value)
        session.left(); assertFalse(session.unlocked.value)
    }

    @Test fun staysOpenForAPicker() {
        session.unlock(); session.awaitResult(); session.left()
        clock += 30_000
        session.returned(); session.resumed()
        assertTrue(session.unlocked.value)
        session.left() // the next time is an ordinary leave
        assertFalse(session.unlocked.value)
    }

    @Test fun locksWhenThePickerTakesTooLong() {
        session.unlock(); session.awaitResult(); session.left()
        clock += LockSession.MAX_AWAY_MS + 1
        session.returned()
        assertFalse(session.unlocked.value)
    }

    @Test fun screenOffLocksEvenDuringAPicker() {
        session.unlock(); session.awaitResult(); session.left(); session.lock()
        session.returned(); session.resumed()
        assertFalse(session.unlocked.value)
    }
}
