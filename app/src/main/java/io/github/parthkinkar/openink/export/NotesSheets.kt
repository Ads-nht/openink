package io.github.parthkinkar.openink.export

import io.github.parthkinkar.openink.canvas.OutlineEntry
import io.github.parthkinkar.openink.model.LinkBox
import io.github.parthkinkar.openink.model.Page

/** One sheet of an exported PDF: a page, and in a side-by-side export the notes next to it. Notes on their own sheet have no [page]. */
data class Sheet(val page: Page?, val note: Page? = null)

/** Where the side notes go in an exported PDF. */
enum class NotesLayout(val label: String) {
    BESIDE("Side by side"),
    AT_END("All at the end"),
    AFTER_EACH("After each page"),
}

/** Which pages and notes an export with side notes has, and in what order. */
object NotesSheets {
    /**
     * A sheet for each of [pages]; a page with several notes pages comes once with each of them, one
     * without notes gets an empty half. With [all], notes whose page is gone come last, on their own.
     */
    fun pair(pages: List<Page>, notes: List<Page>, all: Boolean): List<Sheet> {
        val bySource = notes.groupBy { it.source?.pageId }
        val sheets = pages.flatMap { page -> bySource[page.id]?.map { Sheet(page, it) } ?: listOf(Sheet(page)) }
        return if (all) sheets + lost(pages, notes) else sheets
    }

    /**
     * Each of [pages] and each of [notes] on its own sheet: the notes in the order of their pages,
     * after all of them or ([afterEach]) after each one. With [all], notes whose page is gone come last.
     */
    fun follow(pages: List<Page>, notes: List<Page>, all: Boolean, afterEach: Boolean): List<Sheet> {
        val bySource = notes.groupBy { it.source?.pageId }
        fun notesOf(page: Page) = bySource[page.id].orEmpty().map { Sheet(null, it) }
        val sheets = if (afterEach) pages.flatMap { listOf(Sheet(it)) + notesOf(it) } else pages.map { Sheet(it) } + pages.flatMap(::notesOf)
        return if (all) sheets + lost(pages, notes) else sheets
    }

    private fun lost(pages: List<Page>, notes: List<Page>): List<Sheet> {
        val ids = pages.map { it.id }.toSet()
        return notes.filter { it.source?.pageId !in ids }.map { Sheet(null, it) }
    }

    /** Page → the sheet its notes start on, in an export where they [follow]. */
    fun firstNotes(sheets: List<Sheet>): Map<String, Int> {
        val out = HashMap<String, Int>()
        sheets.forEachIndexed { i, s -> if (s.page == null) s.note?.source?.let { out.putIfAbsent(it.pageId, i) } }
        return out
    }

    /** The outline's last chapter: "Notes", with a line for each page that has some. */
    fun outline(sheets: List<Sheet>): OutlineEntry? {
        val seen = HashSet<String?>()
        val lines = sheets.withIndex().filter { (_, s) -> s.page == null && s.note != null && seen.add(s.note.source?.pageId) }
            .map { (i, s) -> OutlineEntry(s.note!!.source?.let { "Page ${it.number}" } ?: "More notes", i, 0f) }
        return lines.firstOrNull()?.let { OutlineEntry("Notes", it.page, 0f, lines) }
    }

    /** From each page to its notes (the mark in its corner), and from the notes' "Page 7" back to the page. */
    fun links(sheets: List<Sheet>): List<PdfJoiner.Link> {
        val notes = firstNotes(sheets)
        val pages = HashMap<String, Int>()
        sheets.forEachIndexed { i, s -> s.page?.let { pages.putIfAbsent(it.id, i) } }
        return sheets.withIndex().mapNotNull { (i, s) ->
            if (s.page != null) notes[s.page.id]?.let { to ->
                val b = mark(s.page.style.width)
                PdfJoiner.Link(i, LinkBox(b.left - 8f, 0f, s.page.style.width, b.bottom + 8f), to, 0f)
            } else s.note?.source?.let { pages[it.pageId] }?.let { to -> PdfJoiner.Link(i, LABEL, to, 0f) }
        }
    }

    /** Where the mark "Notes" is on a page [width] points wide: the top right corner. */
    fun mark(width: Float) = LinkBox(width - 34f, 2f, width - 3f, 14f)

    /** Around "Page 7" (PagePainter.drawSource). */
    private val LABEL = LinkBox(16f, 8f, 92f, 32f)
}
