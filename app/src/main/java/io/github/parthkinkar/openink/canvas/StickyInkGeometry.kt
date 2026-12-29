package io.github.parthkinkar.openink.canvas

import androidx.ink.strokes.Stroke
import io.github.parthkinkar.openink.model.StickyElement
import kotlin.math.cos
import kotlin.math.sin

/**
 * A note's handwriting is authored in its own unrotated coordinates, from the top-left corner.
 * Width determines the uniform scale; a change in height (including text auto-fit) only changes
 * the clipping area. A folded note retains the dimensions of its open paper.
 */
object StickyInkGeometry {
    fun scale(openWidth: Float, inkBaseWidth: Float): Float {
        if (!openWidth.isFinite() || openWidth <= 0f || !inkBaseWidth.isFinite() || inkBaseWidth <= 0f) return 1f
        return (openWidth / inkBaseWidth).takeIf { it.isFinite() && it > 0f } ?: 1f
    }

    fun scale(note: StickyElement): Float =
        scale(if (note.folded) note.openWidth else note.width, note.inkBaseWidth)

    /**
     * Conservative height needed to retain a stroke's bounding box when text becomes shorter.
     * The folded-off corner removes up to 11% of the open width along the bottom-right diagonal.
     * For a rightmost extent near that corner, reserve just enough extra height that the
     * stroke stays inside even if the new height changes the size of the cutout.
     */
    fun requiredHeightForInkBounds(note: StickyElement, xMax: Float, yMax: Float): Float {
        val width = if (note.folded) note.openWidth else note.width
        val k = scale(note)
        val y = (yMax * k).takeIf { it.isFinite() }?.coerceAtLeast(0f) ?: return 0f
        if (!width.isFinite() || width <= 0f) return y
        val x = (xMax * k).takeIf { it.isFinite() }?.coerceIn(0f, width) ?: width
        val edge = width * 0.89f
        val needed = (y + (x - edge).coerceAtLeast(0f)).takeIf { it.isFinite() } ?: return y
        // A few float ulps keep the painter's separately rounded diagonal from falling inside
        // the bounding-box edge. Notes with ink away from the corner need no extra margin.
        if (x < edge - 4f * Math.ulp(width)) return needed
        return (needed + 4f * Math.ulp(maxOf(width, needed))).takeIf { it.isFinite() } ?: needed
    }

    /** Ink-local coordinates to region coordinates (the same transform used by ElementPainter). */
    fun localToRegion(note: StickyElement, x: Float, y: Float): Pair<Float, Float> {
        val open = note.opened()
        val (left, top) = open.topLeft()
        val a = Math.toRadians(open.rotation.toDouble())
        val c = cos(a).toFloat()
        val s = sin(a).toFloat()
        val k = scale(open)
        return (left + k * (c * x - s * y)) to (top + k * (s * x + c * y))
    }

    /** Inverse transform, used to keep input in the same local frame as the stored strokes. */
    fun regionToLocal(note: StickyElement, x: Float, y: Float): Pair<Float, Float> {
        val open = note.opened()
        val (left, top) = open.topLeft()
        val a = Math.toRadians(open.rotation.toDouble())
        val c = cos(a).toFloat()
        val s = sin(a).toFloat()
        val k = scale(open)
        val dx = x - left
        val dy = y - top
        return ((c * dx + s * dy) / k) to ((-s * dx + c * dy) / k)
    }

    /** The note's strokes an eraser of radius [r] touches on its way from a to b (region coordinates). */
    fun touched(note: StickyElement, ax: Float, ay: Float, bx: Float, by: Float, r: Float): List<Stroke> {
        val (lax, lay) = regionToLocal(note, ax, ay)
        val (lbx, lby) = regionToLocal(note, bx, by)
        return Eraser.strokesTouched(note.ink, lax, lay, lbx, lby, r / scale(note))
    }

    /**
     * Whether an ink-local point is on the open sheet of paper, including the folded-corner
     * cutout. The painter also clips the full stroke geometry to this polygon.
     */
    fun containsLocal(note: StickyElement, x: Float, y: Float): Boolean {
        val open = note.opened()
        val k = scale(open)
        val px = x * k
        val py = y * k
        val fold = minOf(open.width, open.height) * 0.11f
        return px >= 0f && py >= 0f && px <= open.width && py <= open.height &&
            px + py <= open.width + open.height - fold
    }
}
