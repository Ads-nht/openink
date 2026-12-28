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

/** A brief view-only fade retains the strip's visual identity while exposing the answer.
 * The persisted model and all static renderers still draw a completely opaque cover.
 */
internal class TapeFade {
    data class Frame(val alpha: Int, val animating: Boolean)
    private data class Transition(val from: Int, val to: Int, val at: Long)
    private val entries = mutableMapOf<String, Transition>()

    private fun frameAt(t: Transition, now: Long): Frame {
        val progress = ((now - t.at).toFloat() / 150f).coerceIn(0f, 1f)
        return Frame((t.from + (t.to - t.from) * progress).toInt().coerceIn(0, 255), progress < 1f)
    }

    fun frame(id: String, revealed: Boolean, now: Long): Frame {
        val target = if (revealed) 44 else 255
        val previous = entries[id]
        if (previous == null && !revealed) return Frame(255, false)
        val transition = if (previous == null || previous.to != target) {
            val start = previous?.let { frameAt(it, now).alpha } ?: 255
            if (start == target) {
                if (!revealed) entries.remove(id)
                return Frame(target, false)
            }
            Transition(start, target, now).also { entries[id] = it }
        } else previous
        val frame = frameAt(transition, now)
        if (!frame.animating && !revealed) entries.remove(id)
        return frame
    }

    fun forget(id: String) { entries.remove(id) }
    fun clear() { entries.clear() }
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
