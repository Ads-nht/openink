package io.github.parthkinkar.openink.storage

import androidx.ink.strokes.Stroke
import io.github.parthkinkar.openink.model.Element
import io.github.parthkinkar.openink.model.StickyElement
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.io.RandomAccessFile
import java.util.zip.CRC32
import java.util.zip.CheckedOutputStream

/**
 * Native handwriting of a sticky note, separate from page/tile objects JSON. Older local versions
 * can edit that JSON without knowing this file exists. The checksum protects the whole header and
 * StrokeCodec payload, including optional trailing metadata; a partial/corrupt/future file is never
 * mistaken for a valid empty note.
 *
 * Version 1: int magic, int version, float reference open width, StrokeCodec file, int CRC-32.
 */
internal object StickyInkSidecar {
    private const val MAGIC = 0x4F494E4B // "OINK"
    private const val VERSION = 1
    private const val CHECKSUM_SIZE = 4
    private const val MIN_SIZE = 12 + 12 + CHECKSUM_SIZE // header, empty StrokeCodec header, CRC

    internal data class Content(val baseWidth: Float, val strokes: List<Stroke>)

    private fun path(root: File, noteId: String): File? {
        // IDs are generated UUIDs. Do not grant an imported JSON id any path traversal authority.
        if (noteId.isEmpty() || noteId.length > 180 || !noteId.all { it.isLetterOrDigit() || it == '-' || it == '_' }) return null
        return File(root, "notes/$noteId.ink")
    }

    internal fun merge(root: File, elements: List<Element>): List<Element> = elements.map { element ->
        if (element !is StickyElement) element else {
            val file = path(root, element.id)
            val saved = file?.takeIf { it.isFile }?.let { runCatching { read(it) }.getOrNull() }
            if (saved == null) element else element.copy(ink = saved.strokes, inkBaseWidth = saved.baseWidth)
        }
    }

    /**
     * Only a positive base width authorizes replacing the sidecar. A legacy/failed read is empty
     * with zero width, not an instruction to erase. Conversely a positive empty list is a real undo
     * or erase-all, saved as an empty sidecar. Never prune files for removed page/note IDs:
     * undo may still restore an element, and an unreadable objects file may not enumerate all IDs.
     */
    internal fun save(root: File, elements: List<Element>) {
        for (note in elements.filterIsInstance<StickyElement>()) {
            if (note.inkBaseWidth == 0f && note.ink.isEmpty()) continue
            require(note.inkBaseWidth.isFinite() && note.inkBaseWidth > 0f) { "Sticky handwriting needs a reference width" }
            val file = requireNotNull(path(root, note.id)) { "Invalid sticky note ID" }
            // If a note is deliberately given new ink after an unreadable file, retain its raw
            // bytes for possible recovery instead of destroying them. Unrelated writes above do
            // not even open a sidecar that failed to hydrate.
            // Skip byte-identical sidecars: editing one note or a page must not rewrite all
            // other notes' files. Compare as a stream (no large extra buffer for native ink).
            if (file.isFile && runCatching { sameContent(file, note.inkBaseWidth, note.ink) }.getOrDefault(false)) continue
            if (file.exists() && runCatching { validate(file) }.isFailure) {
                val backup = File(file.parentFile, file.name + "." + System.nanoTime() + ".corrupt")
                writeAtomically(backup) { output -> file.inputStream().use { it.copyTo(output) } }
            }
            writeAtomically(file) { write(note.inkBaseWidth, note.ink, it) }
        }
    }

    private class Different : java.io.IOException()
    private fun sameContent(file: File, width: Float, strokes: List<Stroke>): Boolean =
        file.inputStream().buffered().use { existing ->
            try {
                write(width, strokes, object : OutputStream() {
                    override fun write(b: Int) {
                        if (existing.read() != (b and 0xff)) throw Different()
                    }
                    override fun write(b: ByteArray, off: Int, len: Int) {
                        for (i in off until off + len) write(b[i].toInt())
                    }
                })
                existing.read() < 0
            } catch (_: Different) { false }
        }

    internal fun write(baseWidth: Float, strokes: List<Stroke>, output: OutputStream) {
        require(baseWidth.isFinite() && baseWidth > 0f)
        val crc = CRC32()
        val checked = DataOutputStream(CheckedOutputStream(output, crc))
        checked.writeInt(MAGIC)
        checked.writeInt(VERSION)
        checked.writeFloat(baseWidth)
        StrokeCodec.write(strokes, checked)
        checked.flush()
        DataOutputStream(output).also { it.writeInt(crc.value.toInt()); it.flush() }
    }

    /** Verify and decode through the same open descriptor, even if another save replaces the file. */
    internal fun read(file: File): Content = RandomAccessFile(file, "r").use { input ->
        val limit = verify(input)
        input.seek(0L)
        val data = DataInputStream(FileSlice(input, limit).buffered())
        require(data.readInt() == MAGIC) { "Not a sticky handwriting file" }
        require(data.readInt() == VERSION) { "Unsupported sticky handwriting version" }
        val width = data.readFloat()
        require(width.isFinite() && width > 0f) { "Invalid sticky handwriting width" }
        Content(width, StrokeCodec.readBounded(data))
    }

    private fun validate(file: File) { read(file) }

    /** Length excludes the checksum, so it cannot be consumed as an optional StrokeCodec block. */
    private fun verify(input: RandomAccessFile): Long {
        val size = input.length()
        require(size >= MIN_SIZE) { "Truncated sticky handwriting file" }
        val limit = size - CHECKSUM_SIZE
        val crc = CRC32()
        val buffer = ByteArray(8192)
        input.seek(0L)
        var left = limit
        while (left > 0) {
            val n = minOf(left, buffer.size.toLong()).toInt()
            input.readFully(buffer, 0, n)
            crc.update(buffer, 0, n)
            left -= n
        }
        require(input.readInt() == crc.value.toInt()) { "Damaged sticky handwriting file" }
        return limit
    }

    /** Sequential payload view with accurate remaining size; buffered outside for mark/reset. */
    private class FileSlice(private val file: RandomAccessFile, private var left: Long) : InputStream() {
        override fun read(): Int {
            if (left <= 0L) return -1
            return file.read().also { if (it >= 0) left-- }
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (len == 0) return 0
            if (left <= 0L) return -1
            return file.read(b, off, minOf(left, len.toLong()).toInt()).also { if (it > 0) left -= it }
        }

        override fun available(): Int = left.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
    }
}
