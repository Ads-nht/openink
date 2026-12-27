package io.github.parthkinkar.openink.storage

import java.io.OutputStream
import java.util.Locale

/**
 * Writes a one-page PDF that is just a JPEG picture. Android's own PdfDocument stores pictures
 * unpacked (tens of MB for a photo); a PDF may hold the JPEG file as it is.
 */
object JpegPdf {
    /** The [jpeg] file ([pxWidth]×[pxHeight], colour) fills a page of [width]×[height] points. */
    fun write(jpeg: ByteArray, pxWidth: Int, pxHeight: Int, width: Float, height: Float, out: OutputStream) {
        var written = 0L
        val offsets = LongArray(6)
        fun put(bytes: ByteArray) { out.write(bytes); written += bytes.size }
        fun put(text: String) = put(text.toByteArray(Charsets.ISO_8859_1))
        fun pt(v: Float) = String.format(Locale.ROOT, "%.2f", v)
        fun obj(n: Int, body: () -> Unit) { offsets[n] = written; put("$n 0 obj\n"); body(); put("\nendobj\n") }

        put("%PDF-1.4\n")
        put(byteArrayOf('%'.code.toByte(), -30, -29, -49, -45, '\n'.code.toByte())) // says that the file is binary
        obj(1) { put("<< /Type /Catalog /Pages 2 0 R >>") }
        obj(2) { put("<< /Type /Pages /Kids [3 0 R] /Count 1 >>") }
        obj(3) { put("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${pt(width)} ${pt(height)}] /Resources << /XObject << /I 4 0 R >> >> /Contents 5 0 R >>") }
        obj(4) {
            put("<< /Type /XObject /Subtype /Image /Width $pxWidth /Height $pxHeight /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${jpeg.size} >>\nstream\n")
            put(jpeg)
            put("\nendstream")
        }
        val draw = "q ${pt(width)} 0 0 ${pt(height)} 0 0 cm /I Do Q"
        obj(5) { put("<< /Length ${draw.length} >>\nstream\n$draw\nendstream") }
        val table = written
        put("xref\n0 6\n0000000000 65535 f \n")
        for (n in 1..5) put(String.format(Locale.ROOT, "%010d 00000 n \n", offsets[n]))
        put("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n$table\n%%EOF\n")
    }
}
