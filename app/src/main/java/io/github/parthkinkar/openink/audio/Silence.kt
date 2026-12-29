package io.github.parthkinkar.openink.audio

import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import org.json.JSONArray
import java.io.File
import java.nio.ByteOrder
import kotlin.math.log10

/** A quiet part of a recording that playing can jump over, in ms. */
data class Quiet(val start: Long, val end: Long)

/**
 * Which parts of a recording are quiet (pure, unit-tested). What counts as quiet depends on the
 * recording: a lecture hall hums louder than a study.
 */
object Silence {
    /** Loudness is measured in steps this long. */
    const val STEP_MS = 50
    /** Only quiet parts at least this long are jumped over. */
    const val MIN_MS = 2000L
    /** Left of a quiet part after the last word and before the next, so speech doesn't sound chopped. */
    const val KEEP_MS = 300L
    /** A noise this short in the quiet (a click, a pen put down) doesn't end it. */
    private const val CLICK_MS = 100
    /** Speech stands out from the background by at least this much; otherwise nothing is quiet. */
    private const val MIN_RANGE_DB = 12f
    const val FLOOR_DB = -90f

    /** The quiet parts of a recording with loudness [db] (dBFS), one value per [STEP_MS]. */
    fun find(db: FloatArray): List<Quiet> {
        if (db.size * STEP_MS < MIN_MS) return emptyList()
        val sorted = db.sortedArray()
        val background = sorted[sorted.size / 10]
        val speech = sorted[(sorted.size - 1) * 98 / 100]
        val range = speech - background
        if (range < MIN_RANGE_DB) return emptyList()
        val limit = background + (range * 0.3f).coerceIn(5f, 15f)
        val out = ArrayList<Quiet>()
        var from = -1
        var loud = 0
        fun close(end: Int) {
            if (from >= 0) {
                // Nothing to keep before the very beginning or after the very end.
                val a = from.toLong() * STEP_MS + if (from == 0) 0 else KEEP_MS
                val b = end.toLong() * STEP_MS - if (end == db.size) 0 else KEEP_MS
                if ((end - from).toLong() * STEP_MS >= MIN_MS) out += Quiet(a, b)
            }
            from = -1
            loud = 0
        }
        for (i in db.indices) {
            if (db[i] < limit) { if (from < 0) from = i; loud = 0 }
            else if (from >= 0 && ++loud * STEP_MS > CLICK_MS) close(i + 1 - loud)
        }
        close(db.size - loud)
        return out
    }

    /** Where to go on when the sound is at [at] in a quiet part; null = play on. */
    fun jump(quiet: List<Quiet>, at: Long): Long? =
        quiet.firstOrNull { at < it.end }?.takeIf { at >= it.start && it.end - at > 100 }?.end

    /** [by] ms further (or back, when negative), counting only what is heard. */
    fun move(quiet: List<Quiet>, at: Long, by: Long): Long {
        var pos = at
        var left = by
        if (by >= 0) {
            for (q in quiet) {
                if (q.end <= pos) continue
                val heard = (q.start - pos).coerceAtLeast(0)
                if (heard > left) break
                left -= heard
                pos = q.end
            }
            return pos + left
        }
        for (q in quiet.asReversed()) {
            if (q.start >= pos) continue
            val heard = (pos - q.end).coerceAtLeast(0)
            if (heard >= -left) break
            left += heard
            pos = q.start
        }
        return (pos + left).coerceAtLeast(0)
    }

    fun write(quiet: List<Quiet>): String = JSONArray(quiet.flatMap { listOf(it.start, it.end) }).toString()

    fun parse(text: String): List<Quiet> {
        val a = JSONArray(text)
        return (0 until a.length() / 2).map { Quiet(a.getLong(2 * it), a.getLong(2 * it + 1)) }
    }
}

/** Measures how loud a recording is by decoding it once, piece by piece (an hour takes about a minute and a half). */
object LoudnessReader {
    /** dBFS for every [Silence.STEP_MS] of [file]. Blocking; stops early when [go] turns false (then null). */
    fun read(file: File, go: () -> Boolean): FloatArray? {
        val ex = MediaExtractor()
        var codec: MediaCodec? = null
        try {
            ex.setDataSource(file.path)
            val track = (0 until ex.trackCount).firstOrNull { ex.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true } ?: return null
            ex.selectTrack(track)
            val fmt = ex.getTrackFormat(track)
            val c = MediaCodec.createDecoderByType(fmt.getString(MediaFormat.KEY_MIME)!!).also { codec = it }
            c.configure(fmt, null, null, 0)
            c.start()
            val info = MediaCodec.BufferInfo()
            var rate = fmt.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            var channels = fmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
            var isFloat = false
            var out = FloatArray(4096)
            var steps = 0
            var sum = 0.0
            var samples = 0
            var pcm = ShortArray(0)
            var inputDone = false
            while (go()) {
                while (!inputDone) {
                    val i = c.dequeueInputBuffer(0)
                    if (i < 0) break
                    val n = ex.readSampleData(c.getInputBuffer(i)!!, 0)
                    if (n < 0) { c.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); inputDone = true }
                    else { c.queueInputBuffer(i, 0, n, ex.sampleTime, 0); ex.advance() }
                }
                val o = c.dequeueOutputBuffer(info, 5_000)
                if (o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    val f = c.outputFormat
                    rate = f.getInteger(MediaFormat.KEY_SAMPLE_RATE)
                    channels = f.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
                    isFloat = f.containsKey(MediaFormat.KEY_PCM_ENCODING) && f.getInteger(MediaFormat.KEY_PCM_ENCODING) == AudioFormat.ENCODING_PCM_FLOAT
                }
                if (o < 0) continue
                val b = c.getOutputBuffer(o)!!.order(ByteOrder.nativeOrder())
                b.position(info.offset); b.limit(info.offset + info.size)
                val n = info.size / if (isFloat) 4 else 2
                if (pcm.size < n) pcm = ShortArray(n)
                if (isFloat) { val f = b.asFloatBuffer(); for (k in 0 until n) pcm[k] = (f.get(k).coerceIn(-1f, 1f) * 32767).toInt().toShort() }
                else b.asShortBuffer().get(pcm, 0, n)
                val step = rate * channels * Silence.STEP_MS / 1000
                for (k in 0 until n) {
                    val v = pcm[k].toDouble()
                    sum += v * v
                    if (++samples >= step) {
                        if (steps == out.size) out = out.copyOf(steps * 2)
                        out[steps++] = level(sum / samples)
                        sum = 0.0; samples = 0
                    }
                }
                val end = info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0
                c.releaseOutputBuffer(o, false)
                if (end) return out.copyOf(steps)
            }
            return null
        } finally {
            runCatching { codec?.stop() }
            codec?.release()
            ex.release()
        }
    }

    private fun level(meanSquare: Double): Float =
        if (meanSquare <= 0) Silence.FLOOR_DB else (10 * log10(meanSquare / (32768.0 * 32768.0))).toFloat().coerceAtLeast(Silence.FLOOR_DB)
}
