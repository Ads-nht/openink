package io.github.parthkinkar.openink.canvas

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorSpace
import android.graphics.HardwareBufferRenderer
import android.graphics.Matrix
import android.graphics.RenderNode
import android.hardware.HardwareBuffer
import android.os.Build
import android.util.Log
import androidx.annotation.RequiresApi
import androidx.ink.brush.InputToolType
import androidx.ink.rendering.android.canvas.CanvasStrokeRenderer
import androidx.ink.strokes.MutableStrokeInputBatch
import androidx.ink.strokes.Stroke
import java.time.Duration
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.PI
import kotlin.math.cos

/**
 * Does this device's graphics chip draw finished ink right?
 *
 * On Android 14+ the ink library hands finished strokes to the chip as packed triangles (meshes).
 * Ink 1.0.0 unpacks them with a rounding error on chips that calculate with less precision: points
 * near the top of a stroke land one stroke height too low, so ink "bleeds" downwards. This draws a
 * known stroke out of sight, once per start of the app, and compares it with the same stroke drawn
 * as a path. Where they differ, finished ink is drawn as paths, as on Android 10 to 13.
 */
object MeshCheck {
    /** True when meshes come out wrong here. The first reader waits for the check (well under a second). */
    val broken: Boolean by lazy {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) false
        else try {
            check()
        } catch (e: Throwable) {
            Log.w(TAG, "check failed, keeping meshes", e)
            false
        }
    }

    /** Runs the check in the background, so it's done before a notebook opens. */
    fun start() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) thread(name = "MeshCheck") { broken }
    }

    @RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
    private fun check(): Boolean {
        val from = System.nanoTime()
        val stroke = wave()
        val expected = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
        Canvas(expected).let { it.drawColor(Color.WHITE); Brushes.createOffscreenRenderer().draw(it, stroke, Matrix()) }
        val drawn = drawOnChip(stroke) ?: return false
        val stray = strayPixels(pixels(drawn), pixels(expected), WIDTH, HEIGHT, REACH)
        Log.i(TAG, "stray pixels: $stray, ${(System.nanoTime() - from) / 1_000_000} ms")
        return stray >= STRAY_LIMIT
    }

    private fun pixels(b: Bitmap) = IntArray(WIDTH * HEIGHT).also { b.getPixels(it, 0, WIDTH, 0, 0, WIDTH, HEIGHT) }

    /** Many crests: the error hits points near the top of a stroke. */
    private fun wave(): Stroke {
        val inputs = MutableStrokeInputBatch()
        for (i in 0..POINTS) {
            val t = i / POINTS.toFloat()
            val y = HEIGHT / 2f - (HEIGHT / 2f - 12f) * cos(t * 2 * PI * CRESTS).toFloat()
            inputs.add(InputToolType.STYLUS, 10f + t * (WIDTH - 20f), y, i * 4L)
        }
        return Stroke(Brushes.create(Tool.PEN, Color.BLACK, 3f, PenSpec(pressure = 0)), inputs.toImmutable())
    }

    @SuppressLint("WrongConstant")
    @RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
    private fun drawOnChip(stroke: Stroke): Bitmap? {
        val node = RenderNode(TAG).apply {
            setPosition(0, 0, WIDTH, HEIGHT)
            val c = beginRecording()
            c.drawColor(Color.WHITE)
            CanvasStrokeRenderer.create().draw(c, stroke, Matrix())
            endRecording()
        }
        val usage = HardwareBuffer.USAGE_GPU_COLOR_OUTPUT or HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE
        HardwareBuffer.create(WIDTH, HEIGHT, HardwareBuffer.RGBA_8888, 1, usage).use { buffer ->
            HardwareBufferRenderer(buffer).use { renderer ->
                renderer.setContentRoot(node)
                val done = CountDownLatch(1)
                var ok = false
                renderer.obtainRenderRequest().draw({ it.run() }) { result ->
                    ok = result.status == HardwareBufferRenderer.RenderResult.SUCCESS &&
                        result.fence.use { it.await(Duration.ofSeconds(1)) }
                    done.countDown()
                }
                if (!done.await(2, TimeUnit.SECONDS) || !ok) return null
            }
            val shown = Bitmap.wrapHardwareBuffer(buffer, ColorSpace.get(ColorSpace.Named.SRGB)) ?: return null
            return shown.copy(Bitmap.Config.ARGB_8888, false).also { shown.recycle() }
        }
    }

    /** How many dark pixels of [drawn] have no dark pixel of [expected] within [reach]. */
    fun strayPixels(drawn: IntArray, expected: IntArray, width: Int, height: Int, reach: Int): Int {
        var stray = 0
        for (y in 0 until height) for (x in 0 until width) {
            if (!dark(drawn[y * width + x])) continue
            var near = false
            for (ny in maxOf(0, y - reach)..minOf(height - 1, y + reach)) {
                for (nx in maxOf(0, x - reach)..minOf(width - 1, x + reach)) if (dark(expected[ny * width + nx])) near = true
            }
            if (!near) stray++
        }
        return stray
    }

    /** At least about half covered by black ink. */
    private fun dark(argb: Int) = (argb shr 8 and 0xFF) < 128

    private const val TAG = "MeshCheck"
    private const val WIDTH = 256
    private const val HEIGHT = 128
    private const val POINTS = 400
    private const val CRESTS = 5
    /** Meshes and paths differ a little at the edges. */
    private const val REACH = 3
    /** One spike is much more than this. */
    private const val STRAY_LIMIT = 12
}
