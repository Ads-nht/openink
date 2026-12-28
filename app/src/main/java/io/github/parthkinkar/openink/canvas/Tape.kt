package io.github.parthkinkar.openink.canvas

import io.github.parthkinkar.openink.model.TapeElement
import io.github.parthkinkar.openink.model.TapeStyle
import kotlin.math.atan2
import kotlin.math.hypot

internal fun TapeStyle.strip(id: String, ax: Float, ay: Float, bx: Float, by: Float): TapeElement? {
    val length = hypot(bx - ax, by - ay)
    if (!length.isFinite() || length < 2f || !thickness.isFinite() || thickness <= 0f) return null
    return TapeElement(
        id, ax + (bx - ax) / 2, ay + (by - ay) / 2, length, thickness,
        Math.toDegrees(atan2((by - ay).toDouble(), (bx - ax).toDouble())).toFloat(),
        color or 0xFF000000.toInt(), pattern,
    )
}

internal class TapeReveal {
    private val open = mutableSetOf<String>()
    private var hover: String? = null

    fun revealed(id: String) = id == hover || id in open

    fun hover(id: String?): Boolean {
        if (id == hover) return false
        hover = id
        return true
    }

    fun tap(id: String) {
        hover = null
        if (!open.add(id)) open.remove(id)
    }

    fun forget(id: String) {
        if (hover == id) hover = null
        open.remove(id)
    }

    fun clear() {
        open.clear()
        hover = null
    }
}

/** Once a gesture leaves the tap slop it cannot become a tap again by returning. */
internal class TapeTap(private val x: Float, private val y: Float, private val slop: Int) {
    var moved = false
        private set
    private var cancelled = false

    fun sample(sx: Float, sy: Float) {
        if (hypot(sx - x, sy - y) > slop) moved = true
    }

    fun cancel() { cancelled = true }

    fun accepts(quick: Boolean, palm: Boolean) = !cancelled && !moved && quick && !palm
}

/**
 * The first tape hit makes the entire swipe tape-only. Restore earlier edits in their
 * original order, including partial stroke cuts. Stage removals until a clean lift.
 */
internal class TapeErase {
    private val restore = mutableMapOf<String, () -> Unit>()
    private val hits = linkedMapOf<String, Pair<String, TapeElement>>()
    val tapeOnly get() = hits.isNotEmpty()

    fun <T> snapshot(key: String, items: MutableList<T>) {
        if (key in restore) return
        val before = items.toList()
        restore[key] = {
            items.clear()
            items.addAll(before)
        }
    }

    fun hit(key: String, tape: TapeElement) {
        if (!tapeOnly) {
            restore.values.forEach { it() }
            restore.clear()
        }
        hits[tape.id] = key to tape
    }

    fun pending(id: String) = id in hits

    fun finish(cancelled: Boolean): List<Pair<String, TapeElement>> {
        val removed = if (cancelled) emptyList() else hits.values.toList()
        hits.clear()
        restore.clear()
        return removed
    }
}
