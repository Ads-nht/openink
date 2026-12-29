package io.github.parthkinkar.openink.canvas

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import androidx.ink.rendering.android.canvas.CanvasStrokeRenderer
import android.graphics.Paint
import android.graphics.Path
import io.github.parthkinkar.openink.model.Element
import io.github.parthkinkar.openink.model.StickyElement
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/**
 * Folding sticky notes: the fold button on an open note, the small marker of a folded one, and the
 * short animation between them. What folding does to the note itself is in [StickyElement].
 */
object StickyFold {

    /** Open notes as they are, folded ones opened: how exports show them, so no text is missing. */
    fun opened(elements: List<Element>): List<Element> =
        if (elements.none { it is StickyElement && it.folded }) elements
        else elements.map { if (it is StickyElement) it.opened() else it }

    /** Side of the fold button, in points: it sits in the note's margin. */
    private fun buttonSize(e: StickyElement) = StickyMeasure.pad(e).coerceIn(9f, 18f)

    /** PAPER is an open note away from its buttons; only the sticky note tool asks for it ([onPaper]). */
    enum class Control { MARKER, FOLD, PAPER, WRITE, TYPE }

    fun isExplicitAction(control: Control) = control == Control.WRITE || control == Control.TYPE

    /** The same corner geometry is shared by drawing and hit-testing. */
    private fun foldX(e: StickyElement) = e.width / 2 - buttonSize(e) * 0.7f
    private fun buttonY(e: StickyElement) = -e.height / 2 + buttonSize(e) * 0.7f

    /** The switch stays above the first line of the note's text. */
    private fun modeY(e: StickyElement) = -e.height / 2 + buttonSize(e) * 0.5f
    private fun modeWidth(e: StickyElement) = minOf(e.width * 0.45f, buttonSize(e) * 4.5f)
    private fun modeX(e: StickyElement) = -e.width / 2 + buttonSize(e) * 0.25f + modeWidth(e) / 2

    /** Hit an on-screen control in region coordinates, including rotation. */
    fun hit(e: StickyElement, x: Float, y: Float, slop: Float, showMode: Boolean = false): Control? {
        val a = Math.toRadians(-e.rotation.toDouble())
        val dx = x - e.cx
        val dy = y - e.cy
        val lx = (dx * cos(a) - dy * sin(a)).toFloat()
        val ly = (dx * sin(a) + dy * cos(a)).toFloat()
        if (e.folded) return Control.MARKER.takeIf { abs(lx) <= e.width / 2 + slop && abs(ly) <= e.height / 2 + slop }
        val s = buttonSize(e)
        val right = e.width / 2
        val top = -e.height / 2
        // Keep the original forgiving Fold target, except towards the new mode switch.
        // The two targets stay distinct even at a low display zoom.
        val foldSlop = if (showMode) minOf(slop, s * 0.2f) else slop
        if (lx >= right - s * 1.2f - foldSlop && lx <= right + slop &&
            ly >= top - slop && ly <= top + s * 1.2f + slop) return Control.FOLD
        if (showMode && abs(lx - modeX(e)) <= modeWidth(e) / 2 + minOf(slop, s * 0.1f) &&
            abs(ly - modeY(e)) <= s * 0.45f + minOf(slop, s * 0.1f))
            return if (e.width < 112f) {
                if (e.writeMode) Control.TYPE else Control.WRITE
            } else if (lx < modeX(e)) Control.WRITE else Control.TYPE
        return null
    }

    /** Whether a point in the note's region lies on the note, turned or not. */
    fun onPaper(e: StickyElement, x: Float, y: Float): Boolean {
        val a = Math.toRadians(-e.rotation.toDouble())
        val dx = x - e.cx
        val dy = y - e.cy
        return abs(dx * cos(a) - dy * sin(a)) <= e.width / 2 && abs(dx * sin(a) + dy * cos(a)) <= e.height / 2
    }

    fun hits(e: StickyElement, x: Float, y: Float, slop: Float): Boolean = hit(e, x, y, slop) != null

    /** Once the normal tap distance has been crossed, returning to the start isn't a tap. */
    fun isDrag(already: Boolean, dx: Float, dy: Float, tapSlop: Float): Boolean =
        already || hypot(dx, dy) > tapSlop

    /**
     * Moves a note, folded or open. The whole (turned) box stays on its own paper; infinite canvas
     * regions have no bounds. Its size, style, text and passage link are preserved verbatim.
     */
    fun moved(e: StickyElement, dx: Float, dy: Float, pageWidth: Float?, pageHeight: Float?): StickyElement {
        val a = Math.toRadians(e.rotation.toDouble())
        val c = abs(cos(a).toFloat())
        val s = abs(sin(a).toFloat())
        val halfW = (e.width * c + e.height * s) / 2
        val halfH = (e.width * s + e.height * c) / 2
        fun clamp(v: Float, max: Float?, half: Float): Float = when {
            max == null -> v
            max < 2 * half -> v.coerceIn(0f, max) // bigger than the page: its middle stays on it
            else -> v.coerceIn(half, max - half)
        }
        return e.copy(cx = clamp(e.cx + dx, pageWidth, halfW), cy = clamp(e.cy + dy, pageHeight, halfH))
    }

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    /** The mark colour on a note: dark on light notes, light on dark ones. */
    private fun markOn(fillArgb: Int): Int {
        val light = 0.299 * Color.red(fillArgb) + 0.587 * Color.green(fillArgb) + 0.114 * Color.blue(fillArgb)
        return if (light > 110) 0x99000000.toInt() else 0xB3FFFFFF.toInt()
    }

    /** On-screen fold and handwriting mode controls. Never part of the paper raster. */
    fun drawButton(canvas: Canvas, e: StickyElement, showMode: Boolean = false) {
        val s = buttonSize(e)
        canvas.save()
        canvas.translate(e.cx, e.cy)
        canvas.rotate(e.rotation)
        paint.style = Paint.Style.STROKE
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeWidth = s * 0.14f
        paint.color = markOn(e.fillArgb)
        val cx = foldX(e)
        val cy = buttonY(e)
        canvas.drawLine(cx - s * 0.3f, cy, cx + s * 0.3f, cy, paint)
        if (showMode) {
            val mw = modeWidth(e)
            val x = modeX(e)
            val my = modeY(e)
            paint.style = Paint.Style.FILL
            paint.color = (markOn(e.fillArgb) and 0x00FFFFFF) or 0x18000000
            canvas.drawRoundRect(x - mw / 2, my - s * .44f, x + mw / 2, my + s * .44f, s * .25f, s * .25f, paint)
            if (e.width >= 112f) {
                paint.color = (markOn(e.fillArgb) and 0x00FFFFFF) or 0x35000000
                val selected = if (e.writeMode) x - mw / 2 else x
                canvas.drawRoundRect(selected + s * .08f, my - s * .38f, selected + mw / 2 - s * .08f, my + s * .38f, s * .18f, s * .18f, paint)
            }
            paint.color = markOn(e.fillArgb)
            paint.textAlign = Paint.Align.CENTER
            paint.textSize = s * 0.64f
            val baseline = my - (paint.ascent() + paint.descent()) / 2
            if (e.width < 112f) canvas.drawText(if (e.writeMode) "Type" else "Write", x, baseline, paint)
            else {
                canvas.drawText("Write", x - mw / 4, baseline, paint)
                canvas.drawText("Type", x + mw / 4, baseline, paint)
            }
        }
        canvas.restore()
    }

    /** A folded note: a little square of its colour with a turned corner; lines on it if it holds text. */
    fun drawMarker(canvas: Canvas, e: StickyElement) {
        val s = e.width
        canvas.save()
        canvas.translate(e.cx, e.cy)
        canvas.rotate(e.rotation)
        canvas.translate(-s / 2, -s / 2)
        val f = s * 0.3f
        val r = s * 0.12f
        val paper = Path().apply {
            moveTo(r, 0f); lineTo(s - r, 0f); quadTo(s, 0f, s, r); lineTo(s, s - f); lineTo(s - f, s)
            lineTo(r, s); quadTo(0f, s, 0f, s - r); lineTo(0f, r); quadTo(0f, 0f, r, 0f); close()
        }
        paint.style = Paint.Style.FILL
        paint.color = e.fillArgb
        paint.setShadowLayer(1.6f, 0f, 0.8f, 0x55000000)
        canvas.drawPath(paper, paint)
        paint.clearShadowLayer()
        val mark = markOn(e.fillArgb)
        paint.color = (mark and 0x00FFFFFF) or (0x40 shl 24)
        canvas.drawPath(Path().apply { moveTo(s, s - f); lineTo(s - f, s - f); lineTo(s - f, s); close() }, paint)
        paint.style = Paint.Style.STROKE
        paint.strokeCap = Paint.Cap.ROUND
        // A thin edge, so a white or pale marker still shows on white paper.
        paint.strokeWidth = s * 0.035f
        canvas.drawPath(paper, paint)
        if (e.text.isNotBlank() || e.ink.isNotEmpty()) {
            paint.color = mark
            paint.strokeWidth = s * 0.07f
            for ((i, end) in floatArrayOf(0.76f, 0.76f, 0.54f).withIndex()) {
                val y = s * (0.27f + i * 0.2f)
                canvas.drawLine(s * 0.24f, y, s * end, y, paint)
            }
        }
        canvas.restore()
    }

    /** Between folded ([openness] 0) and open (1): the open note, shrunk towards its top-left corner. */
    fun drawBetween(
        canvas: Canvas, open: StickyElement, openness: Float,
        regionToCanvas: Matrix? = null, renderer: CanvasStrokeRenderer? = null,
    ) {
        val marker = open.fold()
        val (x, y) = open.topLeft()
        canvas.save()
        canvas.translate(x, y)
        canvas.rotate(open.rotation)
        val sx = marker.width / open.width + (1 - marker.width / open.width) * openness
        val sy = marker.height / open.height + (1 - marker.height / open.height) * openness
        canvas.scale(sx, sy)
        canvas.rotate(-open.rotation)
        canvas.translate(-x, -y)
        val transform = regionToCanvas?.let { Matrix(it).apply {
            preTranslate(x, y)
            preRotate(open.rotation)
            preScale(sx, sy)
            preRotate(-open.rotation)
            preTranslate(-x, -y)
        } }
        ElementPainter.draw(canvas, open, null, regionToCanvas = transform, inkRenderer = renderer)
        canvas.restore()
    }
}
