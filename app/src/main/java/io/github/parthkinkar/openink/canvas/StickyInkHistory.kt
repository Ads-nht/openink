package io.github.parthkinkar.openink.canvas

import io.github.parthkinkar.openink.model.Element
import io.github.parthkinkar.openink.model.StickyElement

/**
 * The first stroke gives a previously text-only note an authoritative ink reference width.
 * Undo of that stroke MUST keep an explicit empty sidecar, even when the saved step before
 * the stroke had an unknown (zero) reference. Subsequent undo/redo can revisit pre-ink
 * create, edit, move and mode-toggle steps, including removing and re-adding that note.
 *
 * Preserve the authority for the lifetime of the in-memory history. Treat ONLY otherwise
 * identical empty sticky notes with a zero-versus-positive reference width as equal; all
 * non-sticky objects and notes with different actual content retain ordinary equality.
 */
internal class StickyInkHistory {
    private val knownWidths = HashMap<String, Float>()

    private fun knownWidth(e: StickyElement): Float? =
        e.inkBaseWidth.takeIf { it.isFinite() && it > 0f }

    private fun remember(e: Element) {
        if (e is StickyElement) knownWidth(e)?.let { knownWidths[e.id] = it }
    }

    internal fun sameState(a: Element, b: Element): Boolean {
        if (a == b) return true
        if (a !is StickyElement || b !is StickyElement || a.ink.isNotEmpty() || b.ink.isNotEmpty()) return false
        if (!(a.inkBaseWidth == 0f && knownWidth(b) != null ||
                b.inkBaseWidth == 0f && knownWidth(a) != null)) return false
        return a.copy(inkBaseWidth = 0f) == b.copy(inkBaseWidth = 0f)
    }

    internal fun apply(
        elements: MutableList<Element>,
        remove: List<Element>,
        add: List<Element>,
        positions: Map<String, Int>,
    ) {
        // Observe the historical snapshots and actual removed note before additions. The map
        // also survives removal of the entire note so redo can safely recreate an empty note
        // even if disk saves have coalesced and the old non-empty sidecar still exists.
        remove.forEach(::remember)
        add.forEach(::remember)
        val expected = remove.toSet()
        val stickyExpected = remove.filterIsInstance<StickyElement>().groupBy(StickyElement::id)
        elements.removeAll { e ->
            val matches = e in expected || e is StickyElement &&
                stickyExpected[e.id].orEmpty().any { sameState(e, it) }
            if (matches) remember(e)
            matches
        }
        for (historical in add) {
            val e = if (historical is StickyElement && historical.ink.isEmpty() && historical.inkBaseWidth == 0f) {
                knownWidths[historical.id]?.let { historical.copy(inkBaseWidth = it) } ?: historical
            } else historical
            // A note's ID is unique. If an unexpected history/content mismatch occurs retain
            // the live state instead of ever creating a second note with the same ID.
            if (e is StickyElement && elements.any { it is StickyElement && it.id == e.id }) continue
            remember(e)
            val at = positions[e.id]
            if (at == null) elements.add(e) else elements.add(at.coerceIn(0, elements.size), e)
        }
    }

    internal fun clear() = knownWidths.clear()
}
