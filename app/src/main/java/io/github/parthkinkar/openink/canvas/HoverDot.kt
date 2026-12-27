package io.github.parthkinkar.openink.canvas

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.View
import kotlin.math.ceil
import kotlin.math.roundToInt

/**
 * What a hovering pen would draw or erase: a dot in the ink's colour and width, or the eraser's
 * circle. The view is only as big as the dot and moves with the pen, so the page isn't redrawn.
 */
class HoverDot(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = density }
    private var radius = 0f
    var shown = false
        private set

    init { visibility = INVISIBLE }

    /** [widthPx]: the line's width on screen; [darkPaper] picks a thin edge that shows on the page. */
    fun showInk(x: Float, y: Float, widthPx: Float, argb: Int, darkPaper: Boolean) =
        show(x, y, maxOf(widthPx / 2, MIN_RADIUS_DP * density), argb, if (darkPaper) 0xB3FFFFFF.toInt() else 0x80000000.toInt(), density)

    fun showEraser(x: Float, y: Float, radiusPx: Float) = show(x, y, radiusPx, 0, ERASER_ARGB, 1.5f * density)

    fun hide() {
        if (!shown) return
        shown = false
        visibility = INVISIBLE
    }

    private fun show(x: Float, y: Float, r: Float, fillArgb: Int, ringArgb: Int, ringWidth: Float) {
        if (r != radius || fill.color != fillArgb || ring.color != ringArgb) {
            radius = r
            fill.color = fillArgb
            ring.color = ringArgb
            ring.strokeWidth = ringWidth
            invalidate()
        }
        val half = ceil(r + 2 * density).toInt()
        val left = x.roundToInt() - half
        val top = y.roundToInt() - half
        layout(left, top, left + 2 * half, top + 2 * half)
        if (!shown) { shown = true; visibility = VISIBLE }
    }

    override fun onDraw(canvas: Canvas) {
        val c = width / 2f
        if (fill.alpha != 0) canvas.drawCircle(c, c, radius, fill)
        canvas.drawCircle(c, c, radius + ring.strokeWidth / 2, ring)
    }

    companion object {
        /** Blue, so the eraser's circle shows on white and on black paper alike. */
        const val ERASER_ARGB = 0xE64C6EF5.toInt()
        private const val MIN_RADIUS_DP = 1f
    }
}
