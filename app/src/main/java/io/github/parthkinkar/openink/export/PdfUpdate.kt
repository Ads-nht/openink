package io.github.parthkinkar.openink.export

import io.github.parthkinkar.openink.canvas.PdfLinkFile
import io.github.parthkinkar.openink.canvas.PdfLinkFile.Dict
import io.github.parthkinkar.openink.canvas.PdfLinkFile.Name
import io.github.parthkinkar.openink.canvas.PdfLinkFile.Ref
import io.github.parthkinkar.openink.canvas.PdfLinkFile.Word
import io.github.parthkinkar.openink.export.PdfJoiner.bytes
import java.io.File
import java.io.OutputStream
import java.io.RandomAccessFile
import java.math.BigDecimal
import java.math.RoundingMode
import java.util.Locale
import java.util.TreeMap

/**
 * Puts ink and pages into an existing PDF the way the format intends it: everything new is written
 * after the file's own bytes ("incremental update"). Those stay exactly as they were, so the PDF
 * keeps its text, links and sharpness, and cutting the addition off gives the original back.
 *
 * What is added comes from PDFs written by Android's PdfDocument (the parts): their pages become
 * drawings on the PDF's pages, or pages of their own. Pure Kotlin, holds one object in memory at a
 * time. Throws for files [PdfLinkFile] can't read (encrypted or damaged).
 */
object PdfUpdate {

    /** A page of one of the parts (0-based). */
    data class Ink(val part: Int, val page: Int)

    sealed interface Sheet
    /** Page [index] of the PDF, with [ink] drawn over it; [paperArgb]: a colour laid under it (null: none). */
    data class Own(val index: Int, val ink: Ink? = null, val paperArgb: Int? = null) : Sheet
    /** A page that isn't the PDF's. */
    data class Added(val ink: Ink) : Sheet

    /**
     * Writes to [out] what must follow the bytes of [base] so that its pages are [sheets], in that
     * order. [mark] is noted in it ([markOf] finds it again). Returns false, with nothing written,
     * when the PDF already is just that.
     */
    fun write(base: File, parts: List<File>, sheets: List<Sheet>, mark: String, out: OutputStream): Boolean = PdfLinkFile(base).use { pdf ->
        require(sheets.isNotEmpty()) { "No pages" }
        // The same pages in the same order: the page tree can stay as it is.
        val samePages = sheets.size == pdf.pageCount && sheets.withIndex().all { (i, s) -> (s as? Own)?.index == i }
        if (samePages && sheets.all { it is Own && it.ink == null && it.paperArgb == null }) return@use false
        check(pdf.pages.all { it.id != 0 }) { "A page without a number" }

        val w = Writer(out, base.length())
        w.text("\n")
        val offsets = TreeMap<Int, Pair<Long, Int>>() // object → where, generation
        var next = pdf.nextId
        fun put(ref: Ref, body: String) {
            offsets[ref.id] = w.count to ref.gen
            w.text("${ref.id} ${ref.gen} obj\n$body\nendobj\n")
        }
        fun stream(content: String) = Ref(next++).also { put(it, "<</Length ${content.length}>>\nstream\n$content\nendstream") }

        // ---- The parts' objects, under new numbers. The content of a page drawn on another one
        // becomes a drawing that page can use ("form").
        val asDrawing = sheets.mapNotNull { (it as? Own)?.ink }.toSet()
        class Part(val pages: List<PdfLinkFile.Page>, val shift: Int)
        val added = parts.mapIndexed { p, file ->
            PdfLinkFile(file).use { source ->
                val shift = next - 1
                RandomAccessFile(file, "r").use { raw ->
                    val table = PdfJoiner.readTable(raw)
                    next += table.size - 1
                    val pageIds = source.pages.map { it.id }.toSet()
                    val drawings = source.pages.withIndex().filter { (i, _) -> Ink(p, i) in asDrawing }.associate { (_, page) ->
                        ((page.dict["Contents"] as? Ref) ?: error("A page without content")).id to page
                    }
                    for (id in 1 until table.size) {
                        if (id == table.root || id in pageIds || table.offsets[id] <= 0) continue
                        var body = raw.bytes(table.span(id))
                        if (PAGES.containsMatchIn(String(body, 0, minOf(body.size, 200), Charsets.ISO_8859_1).substringBefore("stream"))) continue
                        body = PdfJoiner.renumber(body, shift)
                        drawings[id]?.let { page ->
                            val resources = text(page.dict["Resources"] ?: page.inherited["Resources"] ?: Dict(emptyMap()), shift)
                            val box = page.crop.joinToString(" ") { number(it.toDouble()) }
                            body = PdfJoiner.withEntry(body, "/Type /XObject /Subtype /Form /BBox [$box] /Resources $resources")
                        }
                        offsets[id + shift] = w.count to 0
                        w.write(body)
                        if (body.last() != '\n'.code.toByte()) w.text("\n")
                    }
                }
                Part(source.pages.toList(), shift)
            }
        }

        // ---- The pages
        val root = pdf.trailer["Root"] as? Ref ?: error("No catalog")
        val catalog = pdf.dict(root) ?: error("No catalog")
        val treeRef = catalog["Pages"] as? Ref ?: error("No page tree")
        val save by lazy { stream("q") }
        val kids = ArrayList<Ref>()
        val used = HashSet<Int>()
        for (sheet in sheets) when (sheet) {
            is Added -> {
                val from = added[sheet.ink.part]
                val page = from.pages[sheet.ink.page]
                val map = page.inherited + page.dict.map - "Parent" - "StructParents"
                // What the PDF's page tree passes on isn't meant for this page.
                val own = map + mapOf("Rotate" to 0.0, "CropBox" to map["MediaBox"])
                kids += Ref(next++).also { put(it, text(Dict(own), from.shift, last = "/Parent ${treeRef.id} ${treeRef.gen} R")) }
            }
            is Own -> {
                val page = pdf.pages[sheet.index]
                val again = !used.add(sheet.index)
                val changed = sheet.ink != null || sheet.paperArgb != null
                val ref = if (again) Ref(next++) else page.ref
                kids += ref
                if (!changed && !again && (samePages || page.dict["Parent"] == treeRef)) continue
                val map = HashMap(page.dict.map)
                if (!samePages) { page.inherited.forEach { (k, v) -> map.putIfAbsent(k, v) }; map["Parent"] = treeRef }
                // A second copy can't have the same fields and notes.
                if (again) { map.remove("Annots"); map.remove("StructParents"); map.remove("B") }
                if (changed) {
                    val raw = page.dict["Contents"]
                    val content = when (val v = pdf.value(raw)) { null -> emptyList(); is List<*> -> v; else -> listOf(raw) }
                    val c = page.crop
                    val before = sheet.paperArgb?.let { argb ->
                        val rgb = listOf(16, 8, 0).joinToString(" ") { number((argb shr it and 255) / 255.0) }
                        stream("q $rgb rg ${number(c[0].toDouble())} ${number(c[1].toDouble())} ${number((c[2] - c[0]).toDouble())} ${number((c[3] - c[1]).toDouble())} re f Q\nq")
                    } ?: save
                    var after = "\nQ\n"
                    sheet.ink?.let { ink ->
                        val from = added[ink.part]
                        val drawn = from.pages[ink.page]
                        val resources = pdf.dict(page.dict["Resources"] ?: page.inherited["Resources"])?.map.orEmpty()
                        val drawings = pdf.dict(resources["XObject"])?.map.orEmpty()
                        val name = generateSequence(0) { it + 1 }.map { "OiInk$it" }.first { it !in drawings }
                        map["Resources"] = Dict(resources + ("XObject" to Dict(drawings + (name to Ref((drawn.dict["Contents"] as Ref).id + from.shift)))))
                        after += "q ${placed(page, drawn.crop[2] - drawn.crop[0], drawn.crop[3] - drawn.crop[1])} cm /$name Do Q"
                    }
                    map["Contents"] = listOf(before) + content + stream(after)
                }
                put(ref, text(Dict(map)))
            }
        }
        if (!samePages) {
            val tree = pdf.dict(treeRef) ?: error("No page tree")
            put(treeRef, text(Dict(tree.map - "Parent" + mapOf("Kids" to kids, "Count" to kids.size.toDouble()))))
            // Page numbers of its own would now be on the wrong pages.
            if ("PageLabels" in catalog.map) put(root, text(Dict(catalog.map - "PageLabels")))
        }

        // ---- The table of what's new, in the same form as the file's own
        val keep = pdf.trailer.map.filterKeys { it in setOf("Root", "Info", "ID") }
        val start: Long
        if (pdf.tableIsStream) {
            val id = next++
            start = w.count
            offsets[id] = start to 0
            val rows = offsets.values.flatMap { (at, gen) -> listOf(1) + (4 downTo 0).map { (at shr (8 * it)).toInt() and 255 } + listOf(gen shr 8 and 255, gen and 255) }
            val index = runs(offsets.keys).joinToString(" ") { "${it.first} ${it.count()}" }
            val head = text(Dict(keep), last = "/Type /XRef /Size $next /Prev ${pdf.tableAt} /W [1 5 2] /Index [$index] /Length ${rows.size}")
            w.text("$id 0 obj\n$head\nstream\n")
            w.write(ByteArray(rows.size) { rows[it].toByte() })
            w.text("\nendstream\nendobj\n")
        } else {
            start = w.count
            w.text("xref\n")
            for (run in runs(offsets.keys)) {
                w.text("${run.first} ${run.count()}\n")
                for (id in run) offsets.getValue(id).let { (at, gen) -> w.text("%010d %05d n \n".format(Locale.ROOT, at, gen)) }
            }
            w.text("trailer\n${text(Dict(keep), last = "/Size $next /Prev ${pdf.tableAt}")}\n")
        }
        w.text("$MARK$mark\nstartxref\n$start\n%%EOF\n")
        w.flush()
        true
    }

    /** The mark noted in a PDF Openink wrote into, from its last bytes; null in any other PDF. */
    fun markOf(end: ByteArray): String? =
        String(end, Charsets.ISO_8859_1).let { s -> s.lastIndexOf(MARK).takeIf { it >= 0 }?.let { s.substring(it + MARK.length).substringBefore('\n').trim() } }?.takeIf { it.isNotEmpty() }

    /** How many bytes at the end [markOf] needs. */
    const val MARK_BYTES = 300
    private const val MARK = "%Openink "

    private val PAGES = Regex("/Type\\s*/Pages\\b")

    /** Places a drawing of [width]×[height] points on a page as it's shown (cropped, turned). */
    private fun placed(page: PdfLinkFile.Page, width: Float, height: Float): String {
        val (x0, y0, x1, y1) = page.crop.map { it.toDouble() }
        val turned = page.rotate == 90 || page.rotate == 270
        val sx = (if (turned) y1 - y0 else x1 - x0) / width
        val sy = (if (turned) x1 - x0 else y1 - y0) / height
        val m = when (page.rotate) {
            90 -> listOf(0.0, sx, -sy, 0.0, x1, y0)
            180 -> listOf(-sx, 0.0, 0.0, -sy, x1, y1)
            270 -> listOf(0.0, -sx, sy, 0.0, x0, y1)
            else -> listOf(sx, 0.0, 0.0, sy, x0, y0)
        }
        return m.joinToString(" ", transform = ::number)
    }

    /** Numbers in a row, for the table: 3, 4, 5, 9 → 3..5, 9..9. */
    private fun runs(ids: Collection<Int>): List<IntRange> {
        val runs = ArrayList<IntRange>()
        for (id in ids) if (runs.isNotEmpty() && runs.last().last == id - 1) runs[runs.size - 1] = runs.last().first..id else runs += id..id
        return runs
    }

    // ---- Writing objects ---------------------------------------------------------------------------

    /** An object as it's written in a PDF; references are raised by [shift]. [last]: more entries, for a dictionary. */
    internal fun text(o: Any?, shift: Int = 0, last: String = ""): String = when (o) {
        null -> "null"
        is Dict -> o.map.entries.joinToString(" ", "<<", "$last>>") { (k, v) -> "${name(k)} ${text(v, shift)}" + if (last.isEmpty()) "" else " " }
        is Ref -> "${o.id + shift} ${o.gen} R"
        is Name -> name(o.text)
        is Word -> o.text
        is Double -> number(o)
        is ByteArray -> o.joinToString("", "<", ">") { "%02X".format(it.toInt() and 255) }
        is List<*> -> o.joinToString(" ", "[", "]") { text(it, shift) }
        else -> error("Can't write ${o.javaClass.simpleName}")
    }

    private fun name(s: String) = s.map { c -> if (c in '!'..'~' && c !in "#()<>[]{}/%") "$c" else "#%02X".format(c.code and 255) }.joinToString("", "/")

    internal fun number(v: Double): String =
        if (v == Math.rint(v) && Math.abs(v) < 1e15) v.toLong().toString() else BigDecimal(v).setScale(8, RoundingMode.HALF_UP).stripTrailingZeros().toPlainString()

    private class Writer(private val out: OutputStream, var count: Long) {
        fun write(b: ByteArray) { out.write(b); count += b.size }
        fun text(s: String) = write(s.toByteArray(Charsets.ISO_8859_1))
        fun flush() = out.flush()
    }
}
