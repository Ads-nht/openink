package io.github.parthkinkar.openink.export

import io.github.parthkinkar.openink.canvas.PdfLinkFile
import io.github.parthkinkar.openink.canvas.PdfLinkFile.Name
import io.github.parthkinkar.openink.canvas.PdfLinkFile.Ref
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File

class PdfUpdateTest {
    private fun b(s: String) = s.toByteArray(Charsets.ISO_8859_1)
    private fun temp(bytes: ByteArray) = File.createTempFile("update", ".pdf").apply { deleteOnExit(); writeBytes(bytes) }
    private fun stream(data: String, more: String = "") = "<<$more/Length ${data.length}>> stream\n$data\nendstream"

    /** Three pages in a tree with a branch: size, rotation and resources come from above. */
    private val objects = listOf(
        "<</Type/Catalog/Pages 2 0 R/PageLabels<</Nums[0<</S/r>>]>>/Lang(en \\(x\\))>>",
        "<</Type/Pages/Kids[3 0 R 4 0 R]/Count 3/MediaBox[0 0 200 300]/Rotate 90/Resources<</Font<</F1 9 0 R>>>>>>",
        "<</Type/Page/Parent 2 0 R/Rotate 0/Contents 7 0 R/Annots[]>>",
        "<</Type/Pages/Parent 2 0 R/Kids[5 0 R 6 0 R]/Count 2/CropBox[10 20 200 300]>>",
        "<</Type/Page/Parent 4 0 R/Contents[7 0 R 8 0 R]/Resources<</XObject<</OiInk0 9 0 R>>>>>>",
        "<</Type/Page/Parent 4 0 R>>",
        stream("BT ET"), stream("0 0 m"),
        "<</Type/Font/Subtype/Type1/BaseFont/A#20b#23>>",
    )
    private fun base(objects: List<String> = this.objects, asStream: Boolean = false): File {
        val out = ByteArrayOutputStream()
        out.write(b("%PDF-1.5\n"))
        val at = objects.mapIndexed { i, o -> out.size().also { out.write(b("${i + 1} 0 obj\n$o\nendobj\n")) } }
        val start = out.size()
        if (asStream) {
            val rows = listOf(listOf(0, 0, 0, 0)) + (at + start).map { listOf(1, it shr 8 and 255, it and 255, 0) }
            out.write(b("${at.size + 1} 0 obj\n<</Type/XRef/W[1 2 1]/Size ${at.size + 2}/Root 1 0 R/ID[<01FF><0203>]/Length ${rows.size * 4}>>\nstream\n"))
            rows.flatten().forEach(out::write)
            out.write(b("\nendstream\nendobj\n"))
        } else {
            out.write(b("xref\n0 ${at.size + 1}\n0000000000 65535 f \n" + at.joinToString("") { "%010d 00000 n \n".format(it) }))
            out.write(b("trailer\n<</Size ${at.size + 1}/Root 1 0 R/ID[<01FF><0203>]>>\n"))
        }
        out.write(b("startxref\n$start\n%%EOF")) // no line end, like many real files
        return temp(out.toByteArray())
    }

    /** Laid out like PdfDocument's files. */
    private fun part(vararg data: String): File {
        val tree = 2 + data.size * 2
        val list = listOf("<</Producer (p)>>") + data.flatMapIndexed { i, d ->
            listOf(stream(d), "<</Type /Page\n/Resources <</ProcSet [/PDF]\n/ExtGState <</G3 1 0 R>>>>\n/MediaBox [0 0 100 150]\n/Contents ${2 + i * 2} 0 R\n/StructParents 0\n/Parent $tree 0 R>>")
        } + "<</Type /Pages\n/Count ${data.size}\n/Kids [${data.indices.joinToString(" ") { "${3 + it * 2} 0 R" }}]>>" + "<</Type /Catalog\n/Pages $tree 0 R>>"
        val out = ByteArrayOutputStream()
        out.write(b("%PDF-1.4\n"))
        val at = list.mapIndexed { i, o -> out.size().also { out.write(b("${i + 1} 0 obj\n$o\nendobj\n")) } }
        val start = out.size()
        out.write(b("xref\n0 ${at.size + 1}\n0000000000 65535 f \n" + at.joinToString("") { "%010d 00000 n \n".format(it) }))
        out.write(b("trailer\n<</Size ${at.size + 1}\n/Root ${at.size} 0 R>>\nstartxref\n$start\n%%EOF\n"))
        return temp(out.toByteArray())
    }

    private fun updated(base: File, parts: List<File>, vararg sheets: PdfUpdate.Sheet): File {
        val tail = ByteArrayOutputStream()
        assertTrue(PdfUpdate.write(base, parts, sheets.toList(), "note-1", tail))
        return temp(base.readBytes() + tail.toByteArray())
    }
    private fun own(i: Int, part: Int? = null, page: Int = 0, paper: Int? = null) = PdfUpdate.Own(i, part?.let { PdfUpdate.Ink(it, page) }, paper)

    private fun PdfLinkFile.contents(page: Int): List<String> {
        val c = pages[page].dict["Contents"]
        return ((value(c) as? List<*>) ?: listOfNotNull(c)).map { "${(it as Ref).id}" }
    }

    @Test fun nothingToAddWritesNothing() {
        val out = ByteArrayOutputStream()
        assertFalse(PdfUpdate.write(base(), emptyList(), listOf(own(0), own(1), own(2)), "x", out))
        assertEquals(0, out.size())
    }

    @Test fun inkIsAddedAndTheRestStays() {
        for (asStream in listOf(false, true)) {
            val base = base(asStream = asStream)
            val file = updated(base, listOf(part("first", "second")), own(0), own(1, 0, 1), own(2))
            assertArrayEquals(base.readBytes(), file.readBytes().copyOf(base.length().toInt()))
            PdfLinkFile(file).use { pdf ->
                assertEquals(asStream, pdf.tableIsStream)
                assertEquals(3, pdf.pageCount)
                assertEquals(listOf("7"), pdf.contents(0))
                val page = pdf.pages[1]
                val content = pdf.contents(1)
                assertEquals(4, content.size); assertEquals(listOf("7", "8"), content.subList(1, 3))
                assertEquals(Ref(4), page.dict["Parent"]) // the tree is untouched
                val drawings = pdf.dict(pdf.dict(page.dict["Resources"])!!["XObject"])!!
                assertEquals(Ref(9), drawings["OiInk0"]) // the name was taken
                val ink = pdf.dict(drawings["OiInk1"])!!
                assertEquals(Name("Form"), ink["Subtype"])
                assertEquals(listOf(0.0, 0.0, 100.0, 150.0), ink["BBox"])
                // The drawing's resources point at the part's objects under their new numbers.
                val gs = pdf.dict(pdf.dict(ink["Resources"])!!["ExtGState"])!!["G3"] as Ref
                assertTrue(gs.id > 9); assertTrue(pdf.dict(gs)!!["Producer"] is ByteArray)
                assertEquals(2, (pdf.trailer["ID"] as List<*>).size)
            }
            assertEquals("note-1", PdfUpdate.markOf(file.readBytes().takeLast(PdfUpdate.MARK_BYTES).toByteArray()))
            assertNull(PdfUpdate.markOf(base.readBytes()))
        }
    }

    @Test fun drawingsFollowCropAndRotation() {
        val file = updated(base(), listOf(part("a")), own(0, 0), own(1, 0), own(2))
        val text = String(file.readBytes(), Charsets.ISO_8859_1)
        assertTrue(text, "q 2 0 0 2 0 0 cm /OiInk0 Do Q" in text) // 200×300, not turned
        // Turned by 90°, cropped to 190×280: shown 280 wide and 190 high.
        assertTrue(text, "q 0 2.8 ${PdfUpdate.number(-190.0 / 150)} 0 200 20 cm /OiInk1 Do Q" in text)
    }

    @Test fun pagesAddedMovedDeletedAndRepeated() {
        for (asStream in listOf(false, true)) {
            val file = updated(base(asStream = asStream), listOf(part("new")), own(2), PdfUpdate.Added(PdfUpdate.Ink(0, 0)), own(1), own(2, 0))
            PdfLinkFile(file).use { pdf ->
                assertEquals(4, pdf.pageCount)
                assertEquals(listOf(6, 5), listOf(pdf.pages[0].id, pdf.pages[2].id))
                assertTrue(pdf.pages[3].id != 6)
                assertTrue(pdf.pages.all { it.dict["Parent"] == Ref(2) })
                // What came from the branch above moved to the page itself.
                assertEquals(listOf(10.0, 20.0, 200.0, 300.0), pdf.pages[0].dict["CropBox"])
                assertEquals(90, pdf.pages[0].rotate)
                // The new page takes nothing over from the PDF's tree.
                assertEquals(0, pdf.pages[1].rotate)
                assertArrayEquals(floatArrayOf(0f, 0f, 100f, 150f), pdf.pages[1].crop, 0f)
                val catalog = pdf.dict(pdf.trailer["Root"])!!
                assertNull(catalog["PageLabels"])
                assertArrayEquals(b("en (x)"), catalog["Lang"] as ByteArray)
                assertEquals(Name("A b#"), pdf.dict(Ref(9))!!["BaseFont"])
            }
        }
    }

    @Test fun paperColourLiesUnderThePage() {
        val file = updated(base(), emptyList(), own(0, paper = 0xFFFF0080.toInt()), own(1), own(2))
        val text = String(file.readBytes(), Charsets.ISO_8859_1)
        assertTrue(text, "q 1 0 ${PdfUpdate.number(128 / 255.0)} rg 0 0 200 300 re f Q\nq" in text)
        PdfLinkFile(file).use { assertEquals("7", it.contents(0)[1]) }
    }

    @Test fun writingAgainStartsFromTheOriginal() {
        // An addition on top of an addition works too (a PDF already written into, opened on another tablet).
        val once = updated(base(asStream = true), listOf(part("a")), own(0, 0), own(1), own(2))
        val twice = updated(once, listOf(part("b")), own(0, 0), own(2))
        PdfLinkFile(twice).use { assertEquals(2, it.pageCount); assertEquals(5, it.contents(0).size) }
    }

    @Test fun encryptedFilesAreRefused() {
        val file = temp(b(String(base().readBytes(), Charsets.ISO_8859_1).replace("/ID[<01FF><0203>]", "/Encrypt 9 0 R")))
        assertTrue(runCatching { PdfUpdate.write(file, emptyList(), listOf(own(0)), "x", ByteArrayOutputStream()) }.isFailure)
    }

    /** Set OPENINK_PDFS to a folder with real files and OPENINK_OUT to one for the results: ink on every page, and pages turned around. */
    @Test fun realFiles() {
        val out = File(System.getenv("OPENINK_OUT") ?: return)
        val ink = "1 0 0 RG 3 w 5 5 90 140 re S 0 0 1 RG 5 5 m 50 100 l S"
        File(System.getenv("OPENINK_PDFS")!!).listFiles().orEmpty().filter { it.name.endsWith(".pdf") }.sorted().forEach { f ->
            val line = runCatching {
                val n = PdfLinkFile(f).use { it.pageCount }
                val part = listOf(part(ink))
                val t = System.nanoTime()
                File(out, "ink-${f.name}").writeBytes(updated(f, part, *Array(n) { own(it, 0) }).readBytes())
                val turned = listOf(PdfUpdate.Added(PdfUpdate.Ink(0, 0))) + (n - 1 downTo 0).map { own(it) }
                File(out, "turned-${f.name}").writeBytes(updated(f, part, *turned.toTypedArray()).readBytes())
                "ok, $n pages, ${(System.nanoTime() - t) / 1_000_000} ms"
            }.getOrElse { "FAILED ${it.message}" }
            println("REAL ${f.name}: $line")
        }
    }
}
