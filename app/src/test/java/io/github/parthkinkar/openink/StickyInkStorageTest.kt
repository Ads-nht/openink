package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.model.LinkBox
import io.github.parthkinkar.openink.model.NotebookKind
import io.github.parthkinkar.openink.model.PageStyle
import io.github.parthkinkar.openink.model.PassageLink
import io.github.parthkinkar.openink.model.StickyElement
import io.github.parthkinkar.openink.storage.ClipboardHistory
import io.github.parthkinkar.openink.storage.ElementCodec
import io.github.parthkinkar.openink.storage.NotebookStore
import io.github.parthkinkar.openink.storage.NotebookZip
import io.github.parthkinkar.openink.storage.StickyInkSidecar
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipFile

/**
 * File compatibility tests run without AndroidX Ink's native stroke constructor on the JVM.
 * Empty authoritative stroke lists exercise the real StrokeCodec header and sidecar envelope.
 * A non-empty native stroke round-trip and rendering require the private tablet test.
 */
class StickyInkStorageTest {
    private val root = Files.createTempDirectory("sticky-ink").toFile()
    private val store = NotebookStore(root)

    @After fun clean() { root.deleteRecursively() }

    private fun note(id: String = "note-1") = StickyElement(
        id = id, cx = 180f, cy = 200f, width = 180f, height = 140f, rotation = 27f,
        text = "Study note", fontSize = 16f, textArgb = 0xFF000000.toInt(), fillArgb = 0xFFFFE08A.toInt(),
        link = PassageLink("page-1", listOf(LinkBox(20f, 30f, 50f, 65f)), "Linked passage"),
    )

    private fun withKnownInk(n: StickyElement = note(), base: Float = 180f) =
        n.copy(inkBaseWidth = base, writeMode = true)

    private fun page(id: String): String {
        store.createNotebook(id, NotebookKind.PAGES, PageStyle())
        return store.readInfo(id).pages.single().id
    }

    private fun sidecar(id: String, noteId: String = "note-1") = File(store.notebookDir(id), "notes/$noteId.ink")
    private fun objects(id: String, pageId: String) = File(store.notebookDir(id), "pages/$pageId.objects.json")
    private fun read(id: String, pageId: String) = store.readPageElements(id, pageId).single() as StickyElement

    @Test fun oldTextOnlyObjectsHaveNoHandwritingFieldsOrFiles() {
        val page = page("legacy")
        val plain = note()
        store.writePageElements("legacy", page, listOf(plain))
        assertFalse(sidecar("legacy").exists())
        val json = JSONObject(objects("legacy", page).readText()).getJSONArray("elements").getJSONObject(0)
        assertFalse(json.has("ink")); assertFalse(json.has("inkBaseWidth")); assertFalse(json.has("writeMode"))
        assertEquals(plain, read("legacy", page))
    }

    @Test fun pageSidecarRoundTripKeepsReferenceAndModeOutOfStrokeJson() {
        val page = page("pages")
        val saved = withKnownInk().fold()
        store.writePageElements("pages", page, listOf(saved))
        assertTrue(sidecar("pages").isFile)
        val json = JSONObject(objects("pages", page).readText()).getJSONArray("elements").getJSONObject(0)
        assertFalse(json.has("ink")); assertFalse(json.has("inkBaseWidth")); assertTrue(json.getBoolean("writeMode"))
        val raw = ElementCodec.decode(objects("pages", page).readText()).single() as StickyElement
        assertEquals(0f, raw.inkBaseWidth, 0f) // only the sidecar knows the original ink width
        val foldedBack = read("pages", page)
        assertEquals(saved.cx, foldedBack.cx, .001f)
        assertEquals(saved.cy, foldedBack.cy, .001f)
        assertEquals(saved.copy(cx = 0f, cy = 0f), foldedBack.copy(cx = 0f, cy = 0f))
        val moved = saved.opened().placed(90f, 120f, 250f, 170f, -35f)
        store.writePageElements("pages", page, listOf(moved))
        assertEquals(180f, read("pages", page).inkBaseWidth, 0f)
        assertEquals(moved, read("pages", page))
        assertEquals(saved.link, moved.link)
        assertTrue(saved.ink === moved.ink) // transform changes geometry, not owned strokes
    }

    @Test fun legacyLocalSaveCannotEraseSidecarAndResizeDoesNotChangeReferenceWidth() {
        val page = page("legacyedit")
        store.writePageElements("legacyedit", page, listOf(withKnownInk()))
        val file = sidecar("legacyedit")
        val before = file.readBytes()
        // Older versions rewrite the object metadata without knowledge of note-local ink or writeMode.
        val raw = ElementCodec.decode(objects("legacyedit", page).readText()).single() as StickyElement
        val legacyEdit = raw.copy(text = "Older edit", width = 260f, height = 220f, writeMode = false)
        objects("legacyedit", page).writeText(ElementCodec.encode(listOf(legacyEdit)))
        assertArrayEquals(before, file.readBytes())
        val reopened = read("legacyedit", page)
        assertEquals("Older edit", reopened.text)
        assertEquals(260f, reopened.width, 0f)
        assertEquals(180f, reopened.inkBaseWidth, 0f)
        // Even a JSON-only client of the NEW store must not treat an unknown zero width as erase-all.
        store.writePageElements("legacyedit", page, listOf(legacyEdit.copy(text = "JSON-only edit")))
        assertArrayEquals(before, file.readBytes())
        assertEquals(180f, read("legacyedit", page).inkBaseWidth, 0f)
        store.editElements("legacyedit", page, "0_0") { elements ->
            val loaded = elements.single() as StickyElement
            assertEquals(180f, loaded.inkBaseWidth, 0f)
            listOf(loaded.copy(text = "Graph/background edit"))
        }
        assertEquals(180f, read("legacyedit", page).inkBaseWidth, 0f)
    }

    @Test fun corruptSidecarIsNotDestroyedByReadOrUnrelatedSave() {
        val page = page("corrupt")
        store.writePageElements("corrupt", page, listOf(withKnownInk()))
        val file = sidecar("corrupt")
        val corrupted = file.readBytes().also { it[13] = (it[13].toInt() xor 0x2a).toByte() }
        file.writeBytes(corrupted)
        val unread = read("corrupt", page)
        assertEquals(0f, unread.inkBaseWidth, 0f)
        assertEquals("Study note", unread.text)
        store.writePageElements("corrupt", page, listOf(unread.copy(text = "A normal text edit")))
        assertArrayEquals(corrupted, file.readBytes())
        store.editElements("corrupt", page, "0_0") { elements -> elements.map { (it as StickyElement).copy(width = 220f) } }
        assertArrayEquals(corrupted, file.readBytes())

        // If the owner actually starts a new authoritative ink state, preserve the old bytes as
        // recovery material before replacing the active sidecar. Clearing is explicit, not unknown.
        store.writePageElements("corrupt", page, listOf(withKnownInk(unread, base = 220f)))
        val backups = file.parentFile!!.listFiles().orEmpty().filter { it.name.endsWith(".corrupt") }
        assertEquals(1, backups.size)
        assertArrayEquals(corrupted, backups.single().readBytes())
        assertEquals(220f, read("corrupt", page).inkBaseWidth, 0f)
    }

    @Test fun emptyAuthoritativeStateAndUndoNeverPruneOrphanedSidecars() {
        val page = page("history")
        val note = withKnownInk()
        store.writePageElements("history", page, listOf(note))
        val file = sidecar("history")
        assertTrue(file.isFile)
        assertTrue(StickyInkSidecar.read(file).strokes.isEmpty())
        assertEquals(180f, StickyInkSidecar.read(file).baseWidth, 0f)
        val original = file.readBytes()
        // Delete note, remove page, or fail to parse a page: no sidecar GC while history can revive it.
        store.writePageElements("history", page, emptyList())
        assertArrayEquals(original, file.readBytes())
        store.writePageElements("history", page, listOf(note)) // Undo restores the same stable id.
        assertEquals(note, read("history", page))
        objects("history", page).writeText("{malformed JSON")
        assertTrue(store.readPageElements("history", page).isEmpty())
        assertArrayEquals(original, file.readBytes())
        store.writeInfo("history", store.readInfo("history").copy(pages = emptyList()))
        assertArrayEquals(original, file.readBytes())
    }

    @Test fun infiniteTileAndClipboardCopiesCarryOwnInkIntoNewNotebookIds() {
        store.createNotebook("canvas", NotebookKind.CANVAS, PageStyle())
        val n = withKnownInk()
        store.writeTile("canvas", "0_0", emptyList(), listOf(n))
        assertEquals(n, store.readTiles("canvas").getValue("0_0").elements.single())

        val clipboardRoot = File(root, "clipboard")
        val history = ClipboardHistory(clipboardRoot)
        history.add(emptyList(), listOf(n), null, n.width, n.height)
        val clipId = history.entries.value.single().id
        assertTrue(File(clipboardRoot, "$clipId/notes/note-1.ink").isFile)
        val reloaded = ClipboardHistory(clipboardRoot).also { it.load() }.read(clipId)!!
        assertEquals(n, reloaded.elements.single())
        // Paste/duplicate creates a fresh element id (the canvas's existing withNewId path).
        val pasted = (reloaded.elements.single() as StickyElement).copy(id = "pasted-note", cx = 100f)
        val destinationPage = page("destination")
        store.writePageElements("destination", destinationPage, listOf(pasted))
        assertFalse(sidecar("destination", "note-1").exists())
        assertTrue(sidecar("destination", "pasted-note").exists())
        assertEquals(pasted, read("destination", destinationPage))
        assertArrayEquals(sidecar("canvas").readBytes(), sidecar("destination", "pasted-note").readBytes())
    }

    @Test fun modernZipAndOlderLocalRezipKeepTheSidecarByStableId() {
        val page = page("zip")
        val n = withKnownInk()
        store.writePageElements("zip", page, listOf(n))
        val rawSidecar = sidecar("zip").readBytes()
        val archive = File(root, "modern.openink")
        NotebookZip.zip(store.notebookDir("zip"), archive)
        ZipFile(archive).use { z -> assertTrue(z.getEntry("notes/note-1.ink") != null) }
        NotebookZip.unzip(archive, store.notebookDir("restored"))
        assertEquals(n, read("restored", page))

        // An older app that opens this archive, edits its JSON, and rezips the same local folder
        // walks unknown files too. It keeps handwriting even though it cannot display it.
        val legacy = ElementCodec.decode(objects("restored", page).readText()).single() as StickyElement
        objects("restored", page).writeText(ElementCodec.encode(listOf(legacy.copy(text = "Older ZIP edit", width = 250f, writeMode = false))))
        val rezipped = File(root, "older-rezip.openink")
        NotebookZip.zip(store.notebookDir("restored"), rezipped)
        NotebookZip.unzip(rezipped, store.notebookDir("restored-again"))
        val back = read("restored-again", page)
        assertEquals("Older ZIP edit", back.text)
        assertEquals(250f, back.width, 0f)
        assertEquals(180f, back.inkBaseWidth, 0f)
        assertArrayEquals(rawSidecar, sidecar("restored-again").readBytes())
    }

    @Test fun staleOlderArchiveWithoutTheNoteFilesHasExistingReplacementRisk() {
        val page = page("fresh")
        store.writePageElements("fresh", page, listOf(withKnownInk()))
        assertTrue(sidecar("fresh").exists())

        val stale = store.notebookDir("stale").apply { mkdirs() }
        File(stale, "notebook.json").writeBytes(File(store.notebookDir("fresh"), "notebook.json").readBytes())
        File(stale, "pages").mkdirs()
        File(stale, "pages/$page.objects.json").writeText(ElementCodec.encode(listOf(note().copy(text = "Stale text"))))
        val archive = File(root, "stale.openink")
        NotebookZip.zip(stale, archive)
        NotebookZip.unzip(archive, store.notebookDir("fresh"))
        // Existing NotebookZip.replace semantics: do not claim arbitrary stale-device sync is safe.
        assertFalse(sidecar("fresh").exists())
        assertEquals(0f, read("fresh", page).inkBaseWidth, 0f)

        // A stale archive that does not even contain the new note also cannot recreate that note.
        File(stale, "pages/$page.objects.json").delete()
        store.writePageElements("fresh", page, listOf(withKnownInk()))
        val missingNote = File(root, "stale-without-note.openink")
        NotebookZip.zip(stale, missingNote)
        NotebookZip.unzip(missingNote, store.notebookDir("fresh"))
        assertTrue(store.readPageElements("fresh", page).isEmpty())
        assertFalse(sidecar("fresh").exists())
    }
    @Test fun editingOneNoteDoesNotRewriteAnotherNotesInkFile() {
        val p = page("separate")
        val first = withKnownInk(note("first"))
        val second = withKnownInk(note("second"))
        store.writePageElements("separate", p, listOf(first, second))
        val otherFile = sidecar("separate", "second")
        val original = otherFile.readBytes()
        assertTrue(otherFile.setLastModified(1000000000000L))
        val stamp = otherFile.lastModified()
        store.writePageElements("separate", p, listOf(first.copy(inkBaseWidth = 240f), second))
        assertArrayEquals(original, otherFile.readBytes())
        assertEquals(stamp, otherFile.lastModified())
        assertEquals(240f, StickyInkSidecar.read(sidecar("separate", "first")).baseWidth, 0f)
    }

}
