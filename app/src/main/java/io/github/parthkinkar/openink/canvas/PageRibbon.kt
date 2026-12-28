package io.github.parthkinkar.openink.canvas

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path

/**
 * The small red ribbon of a bookmarked page. It stays outside the page, so it never covers what's
 * on it: right of the top corner, or in the gap above the corner when there's no room beside it.
 */
internal class PageRibbon(private val density: Float) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = ARGB }
    private val path = Path()

    /** [right] and [top] are the page's edges on screen, [gap] the space between two pages there. */
    fun draw(canvas: Canvas, right: Float, top: Float, gap: Float, viewWidth: Float) {
        val s = place(right, top, gap, viewWidth, density) ?: return
        path.rewind()
        path.moveTo(s.x, s.y)
        path.lineTo(s.x + s.width, s.y)
        path.lineTo(s.x + s.width, s.y + s.height)
        path.lineTo(s.x + s.width / 2, s.y + s.height * 0.76f)
        path.lineTo(s.x, s.y + s.height)
        path.close()
        canvas.drawPath(path, paint)
    }

    data class Spot(val x: Float, val y: Float, val width: Float, val height: Float)

    companion object {
        const val ARGB = 0xFFE03131.toInt()
        private const val WIDTH = 14f
        private const val HEIGHT = 22f
        private const val SPACE = 5f
        private const val LEAST = 8f

        /** Where the ribbon goes on screen; null = no room for one that can be seen. */
        fun place(right: Float, top: Float, gap: Float, viewWidth: Float, density: Float): Spot? {
            val space = SPACE * density
            if (right + 2 * space + WIDTH * density <= viewWidth) return Spot(right + space, top + space, WIDTH * density, HEIGHT * density)
            val height = minOf(HEIGHT * density, gap - space)
            if (height < LEAST * density) return null
            val width = height * WIDTH / HEIGHT
            return Spot(minOf(right, viewWidth) - 2 * space - width, top - space / 2 - height, width, height)
        }
    }
}
