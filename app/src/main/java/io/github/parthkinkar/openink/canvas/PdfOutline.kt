package io.github.parthkinkar.openink.canvas

import io.github.parthkinkar.openink.model.Page
import java.io.File
import java.util.concurrent.ConcurrentHashMap

/**
 * An entry of a PDF's own outline (its "bookmarks": chapters and sections). It leads to [page]
 * (0-based; −1: nowhere) at height [y] in points from the top (null: the page as a whole).
 */
data class OutlineEntry(val title: String, val page: Int, val y: Float?, val children: List<OutlineEntry> = emptyList())

/** An entry in the list: [id] is its place in the whole outline, [parent] its parent's id or −1. */
data class OutlineRow(val id: Int, val title: String, val page: Int, val y: Float?, val depth: Int, val parent: Int, val hasChildren: Boolean)

/** A line on screen: an entry of the outline, or one of the user's own bookmarks ([row] = null). */
data class OutlineLine(val row: OutlineRow?, val title: String, val page: Int, val depth: Int)

/** The outline of a notebook's imported PDFs, and the rules of its list. */
object PdfOutline {
    /** Outlines as they are in the files; an imported PDF never changes. */
    private val known = ConcurrentHashMap<String, List<OutlineEntry>>()

    /** The outline of a PDF file; empty when it has none or can't be read (encrypted, damaged). */
    fun of(file: File): List<OutlineEntry> = known.getOrPut(file.path) {
        runCatching { PdfLinkFile(file).use { it.outline() } }.getOrDefault(emptyList())
    }

    /**
     * The outline of a notebook with these [pages] (null: not a page of a PDF), whose PDFs are in
     * [dir]: entries lead to places in [pages]. Several PDFs come one after another. Reads files.
     */
    fun ofPages(dir: File, pages: List<Page?>): List<OutlineEntry> {
        val byAsset = LinkedHashMap<String, HashMap<Int, Int>>()
        pages.forEachIndexed { i, page ->
            page?.imported?.let { byAsset.getOrPut(it.asset) { HashMap() }.putIfAbsent(it.pageIndex, i) }
        }
        return byAsset.flatMap { (asset, places) -> placed(of(File(dir, asset))) { places[it] ?: -1 } }
    }

    /**
     * The outline with its pages moved to where [pageOf] says (−1: gone). An entry whose page is
     * gone is left out, unless there are sections left under it: then it leads to the first of them.
     */
    fun placed(entries: List<OutlineEntry>, pageOf: (Int) -> Int): List<OutlineEntry> = entries.mapNotNull { e ->
        val children = placed(e.children, pageOf)
        val page = if (e.page < 0) -1 else pageOf(e.page)
        when {
            page >= 0 -> e.copy(page = page, children = children)
            children.isNotEmpty() -> children.first().let { e.copy(page = it.page, y = it.y, children = children) }
            else -> null
        }
    }

    /** All entries in reading order. */
    fun rows(entries: List<OutlineEntry>): List<OutlineRow> {
        val out = ArrayList<OutlineRow>()
        fun add(list: List<OutlineEntry>, depth: Int, parent: Int) {
            for (e in list) {
                val id = out.size
                out += OutlineRow(id, e.title, e.page, e.y, depth, parent, e.children.isNotEmpty())
                add(e.children, depth + 1, id)
            }
        }
        add(entries, 0, -1)
        return out
    }

    /** The section being read at height [y] of [page]: the one that starts last before it, or −1. */
    fun current(rows: List<OutlineRow>, page: Int, y: Float): Int {
        var best: OutlineRow? = null
        for (r in rows) {
            val top = r.y ?: 0f
            if (r.page > page || (r.page == page && top > y + 1f)) continue
            val b = best
            if (b == null || r.page > b.page || (r.page == b.page && top >= (b.y ?: 0f))) best = r
        }
        return best?.id ?: -1
    }

    /** What is unfolded at first: the way to section [current] and what is right under it. */
    fun openAt(rows: List<OutlineRow>, current: Int): Set<Int> {
        val open = HashSet<Int>()
        var at = current
        while (at in rows.indices) { if (rows[at].hasChildren) open += at; at = rows[at].parent }
        // A single entry around everything (often the book's title) would hide the chapters.
        rows.singleOrNull { it.depth == 0 }?.takeIf { it.hasChildren }?.let { open += it.id }
        return open
    }

    /** The chapter that section [id] is in: its outermost entry, but never the book's title around all chapters. */
    fun chapter(rows: List<OutlineRow>, id: Int): OutlineRow? = rows.getOrNull(currentShown(rows, visible(rows, openAt(rows, -1)), id))

    /** The entries that show when only those in [open] are unfolded. */
    fun visible(rows: List<OutlineRow>, open: Set<Int>): List<OutlineRow> {
        val shown = BooleanArray(rows.size)
        return rows.filter { r -> (r.parent < 0 || (shown[r.parent] && r.parent in open)).also { shown[r.id] = it } }
    }

    /** [current] or, when it's folded away, the entry it is folded into. */
    fun currentShown(rows: List<OutlineRow>, visible: List<OutlineRow>, current: Int): Int {
        val ids = visible.mapTo(HashSet()) { it.id }
        var at = current
        while (at >= 0 && at !in ids) at = rows[at].parent
        return at
    }

    /**
     * The shown entries with the user's [bookmarks] (page to name, in page order) among them, each
     * after the last shown section that starts on its page or before. So none is folded away.
     */
    fun lines(visible: List<OutlineRow>, bookmarks: List<Pair<Int, String>>): List<OutlineLine> {
        val after = bookmarks.groupBy { (page, _) ->
            visible.indices.filter { visible[it].page <= page }.maxWithOrNull(compareBy({ visible[it].page }, { it })) ?: -1
        }
        fun marks(i: Int) = after[i].orEmpty().map { (page, name) -> OutlineLine(null, name, page, visible.getOrNull(i)?.depth ?: 0) }
        return marks(-1) + visible.flatMapIndexed { i, r -> listOf(OutlineLine(r, r.title, r.page, r.depth)) + marks(i) }
    }

    /** Whether [title] has every word of [query] in it. */
    fun matches(title: String, query: String) = query.trim().split(Regex("\\s+")).all { title.contains(it, ignoreCase = true) }

    /** The entries above row [id], outermost first: "Kernels › Dual form". */
    fun path(rows: List<OutlineRow>, id: Int): String =
        generateSequence(rows[id].parent) { rows.getOrNull(it)?.parent }.takeWhile { it >= 0 }.map { rows[it].title }.toList().reversed().joinToString(" › ")
}
