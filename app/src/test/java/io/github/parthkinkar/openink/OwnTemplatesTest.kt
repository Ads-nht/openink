package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.model.PageStyle
import io.github.parthkinkar.openink.model.PageTemplate
import io.github.parthkinkar.openink.model.PaperSize
import io.github.parthkinkar.openink.model.PdfBackground
import io.github.parthkinkar.openink.storage.JpegPdf
import io.github.parthkinkar.openink.storage.OwnKind
import io.github.parthkinkar.openink.storage.OwnTemplate
import io.github.parthkinkar.openink.storage.PageStyleJson
import io.github.parthkinkar.openink.storage.TemplateException
import io.github.parthkinkar.openink.storage.TemplateStore
import io.github.parthkinkar.openink.storage.TemplateStore.State
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File

class OwnTemplatesTest {
    private val settings = OwnTemplate("a", "Lecture", OwnKind.SETTINGS, PageStyle(PageTemplate.CORNELL, PaperSize.A5, density = 7, mirrored = true), createdAt = 10)
    private val picture = OwnTemplate("b", "Letterhead", OwnKind.PICTURE, PageStyle(customWidth = 595f, customHeight = 300f, own = "b"), createdAt = 20)
    private val pdf = OwnTemplate("c", "Form", OwnKind.PDF, PageStyle(customWidth = 400f, customHeight = 500f, own = "c"), pdfPage = 3, createdAt = 30)

    private fun temp() = File.createTempFile("template", ".pdf").apply { deleteOnExit() }
    private fun packed(t: OwnTemplate, background: ByteArray?) = ByteArrayOutputStream().also { out ->
        TemplateStore.pack(t, background?.let { b -> temp().apply { writeBytes(b) } }, out)
    }.toByteArray()

    @Test fun listSurvivesSaving() {
        val s = State(listOf(settings, picture, pdf), mapOf("gone" to 5L))
        assertEquals(s, TemplateStore.parse(JSONObject(TemplateStore.toJson(s).toString())))
    }

    @Test fun unknownKindsAndBadIdsAreLeftOut() {
        val o = TemplateStore.toJson(State(listOf(settings, picture, pdf)))
        o.getJSONArray("templates").getJSONObject(0).put("kind", "HOLOGRAM")
        o.getJSONArray("templates").getJSONObject(1).put("id", "../../library")
        assertEquals(listOf(pdf), TemplateStore.parse(o).templates)
    }

    @Test fun mergeTakesBothAndTheNewerName() {
        val renamed = settings.copy(name = "Course", changedAt = 50)
        val here = State(listOf(settings, picture), rev = 4)
        val there = State(listOf(renamed, pdf), rev = 9)
        for ((x, y) in listOf(here to there, there to here)) assertEquals(listOf(renamed, picture, pdf), TemplateStore.merged(x, y).templates)
        assertEquals(4, TemplateStore.merged(here, there).rev)
    }

    @Test fun deletedStaysDeleted() {
        val deleted = State(emptyList(), mapOf("a" to 40L))
        val renamedLater = State(listOf(settings.copy(name = "New", changedAt = 99)))
        assertTrue(TemplateStore.merged(deleted, renamedLater).templates.isEmpty())
        assertTrue(TemplateStore.merged(renamedLater, deleted).templates.isEmpty())
    }

    @Test fun mergingTwiceChangesNothing() {
        val m = TemplateStore.merged(State(listOf(pdf, settings)), State(listOf(picture), mapOf("c" to 60L)))
        assertEquals(m, TemplateStore.merged(m, m))
    }

    @Test fun sharedFileComesBack() {
        val bytes = ByteArray(200_000) { (it * 31).toByte() }
        val to = temp()
        assertEquals(pdf, TemplateStore.unpack(ByteArrayInputStream(packed(pdf, bytes)), to))
        assertArrayEquals(bytes, to.readBytes())
        assertEquals(settings, TemplateStore.unpack(ByteArrayInputStream(packed(settings, null)), temp()))
    }

    @Test fun otherFilesAreRefused() {
        fun refuse(bytes: ByteArray) = assertThrows(TemplateException::class.java) { TemplateStore.unpack(ByteArrayInputStream(bytes), temp()) }
        refuse(ByteArray(0))
        refuse("%PDF-1.4 not a template".toByteArray())
        refuse(packed(picture, null)) // its background is missing
    }

    @Test fun backgroundNamesItsTemplate() {
        assertEquals("b", PdfBackground.ofTemplate("b", 0).templateId)
        assertEquals("", PdfBackground("6d1e.pdf", 0).templateId)
    }

    @Test fun styleKeepsItsTemplateOnlyWhenSet() {
        assertEquals("b", PageStyleJson.read(PageStyleJson.write(picture.style, JSONObject())).own)
        assertFalse(PageStyleJson.write(PageStyle(), JSONObject()).has("own"))
        val plain = picture.style.withoutOwn()
        assertEquals("", plain.own)
        assertFalse(plain.hasPdfSize)
        assertTrue(plain.landscape)
        assertEquals(settings.style, settings.style.withoutOwn())
    }

    @Test fun jpegPdfIsWellFormed() {
        val jpeg = ByteArray(5000) { (it * 7).toByte() }
        val bytes = ByteArrayOutputStream().also { JpegPdf.write(jpeg, 40, 30, 595f, 446.25f, it) }.toByteArray()
        val text = String(bytes, Charsets.ISO_8859_1)
        val table = text.substringAfterLast("startxref\n").substringBefore("\n").toInt()
        assertTrue(text.startsWith("xref\n0 6\n", table))
        val rows = text.substring(table).lines().drop(3).take(5)
        rows.forEachIndexed { i, row -> assertEquals(19, row.length); assertTrue(text.startsWith("${i + 1} 0 obj\n", row.take(10).toInt())) }
        assertTrue(text.contains("/MediaBox [0 0 595.00 446.25]"))
        assertTrue(text.contains(String(jpeg, Charsets.ISO_8859_1) + "\nendstream"))
    }
}
