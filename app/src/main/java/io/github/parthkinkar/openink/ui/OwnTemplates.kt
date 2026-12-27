package io.github.parthkinkar.openink.ui

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.util.LruCache
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import io.github.parthkinkar.openink.OpeninkApp
import io.github.parthkinkar.openink.canvas.PdfPageSource
import io.github.parthkinkar.openink.model.PageStyle
import io.github.parthkinkar.openink.model.PdfBackground
import io.github.parthkinkar.openink.storage.OwnKind
import io.github.parthkinkar.openink.storage.OwnTemplate
import io.github.parthkinkar.openink.storage.TemplateException
import io.github.parthkinkar.openink.storage.TemplateStore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File

/** The background of the page being edited, for when its template was deleted since: folder and PDF page. */
internal val LocalPageBackground = compositionLocalOf<Pair<File, PdfBackground>?> { null }

private val pictures = LruCache<String, Bitmap>(24)

/** A small picture of [style]'s own background, once it's drawn; null without one. */
@Composable
internal fun ownPicture(style: PageStyle): Bitmap? {
    val id = style.own
    if (id.isEmpty()) return null
    val store = (LocalContext.current.applicationContext as OpeninkApp).templates
    val onPage = LocalPageBackground.current
    val arrivals by store.arrivals.collectAsState()
    val picture by produceState(pictures.get(id), id, arrivals) {
        if (value != null && pictures.get(id) === value) return@produceState
        value = withContext(Dispatchers.IO) {
            val t = store.state.value.get(id)
            val (dir, bg) = if (t != null && store.file(id).exists()) store.file(id).run { parentFile!! to PdfBackground(name, t.pdfPage) }
                else onPage?.takeIf { it.second.templateId == id } ?: return@withContext null
            val scale = 700f / maxOf(style.width, style.height)
            PdfPageSource(dir).use { it.render(bg, scale) }
        }?.also { pictures.put(id, it) }
    }
    return picture
}

/** Draws [picture] over a whole page of [style], for the `background` of PagePainter.drawPaper. */
internal fun pictureBackground(picture: Bitmap?, style: PageStyle): ((android.graphics.Canvas) -> Unit)? = picture?.let { b ->
    { c -> c.drawBitmap(b, null, android.graphics.RectF(0f, 0f, style.width, style.height), android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG)) }
}

private sealed interface OwnStep {
    data class ChoosePage(val pdf: File, val name: String, val pages: Int) : OwnStep
    /** Asks for a name, then makes the template. */
    class Name(val suggested: String, val make: suspend (String) -> OwnTemplate) : OwnStep
    class Rename(val t: OwnTemplate) : OwnStep
    class Delete(val t: OwnTemplate) : OwnStep
    class Working(val text: String) : OwnStep
    class Problem(val text: String) : OwnStep
}

/**
 * "My templates": a + tile, then the user's own. [plainOnly]: the page keeps its PDF, or it's a
 * canvas, so templates with a background can't be used.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun OwnTemplateList(style: PageStyle, forCanvas: Boolean, pdfPage: Boolean, onPick: (PageStyle) -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    val app = context.applicationContext as OpeninkApp
    val store = app.templates
    val state by store.state.collectAsState()
    val arrivals by store.arrivals.collectAsState()
    val scope = rememberCoroutineScope()
    val c = Oi.colors
    var step by remember { mutableStateOf<OwnStep?>(null) }
    val plainOnly = forCanvas || pdfPage

    fun lookOf(t: OwnTemplate) = if (plainOnly) t.style.onSizeOf(style.withoutOwn()) else t.style
    fun usable(t: OwnTemplate) = !(plainOnly && t.hasBackground) && !(forCanvas && !t.style.template.endless)
    /** Runs [work] with a "please wait" box; what goes wrong is told in words. */
    fun work(text: String, failed: String, block: suspend () -> Unit) {
        step = OwnStep.Working(text)
        scope.launch {
            step = try {
                block()
                if (step is OwnStep.Working) null else step
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) { // also OutOfMemoryError on a huge picture
                android.util.Log.w("OpeninkTemplates", failed, e)
                OwnStep.Problem(if (e is TemplateException) "$failed ${e.message}" else failed)
            }
        }
    }

    val pickPicture = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) step = OwnStep.Name(nameOf(context, uri, "My picture")) { name -> store.fromPicture(name, ImageDecoder.createSource(context.contentResolver, uri)) }
    }
    val pickPdf = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) work("Opening the PDF…", "This PDF can't be opened. It may be damaged or have a password.") {
            val (file, pages) = withContext(Dispatchers.IO) { copyPdf(context, uri) }
            val name = nameOf(context, uri, "My page")
            step = if (pages == 1) OwnStep.Name(name) { store.fromPdf(it, file, 0) } else OwnStep.ChoosePage(file, name, pages)
        }
    }
    val openFile = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) work("Opening the template…", "This file can't be opened.") {
            val t = store.open(withContext(Dispatchers.IO) { context.contentResolver.openInputStream(uri) } ?: throw java.io.FileNotFoundException())
            Toast.makeText(context, "“${t.name}” is in My templates", Toast.LENGTH_SHORT).show()
            if (usable(t)) onPick(lookOf(t))
        }
    }

    Column(modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 20.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        val shown = arrivals.let { state.templates.filter(::usable) }
        TemplateSection("My templates") {
            NewTile(
                canSaveSettings = style.own.isEmpty(), plainOnly = plainOnly,
                onSettings = { step = OwnStep.Name(style.template.label) { store.fromStyle(it, style) } },
                onPicture = { pickPicture.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) },
                onPdf = { pickPdf.launch(arrayOf("application/pdf")) },
                onOpen = { openFile.launch(arrayOf("*/*")) },
            )
            shown.asReversed().forEach { t ->
                val ready = store.ready(t)
                val look = lookOf(t)
                TemplateTile(look, t.name, if (t.hasBackground) style.own == t.id else style == look, forCanvas, onClick = {
                    if (ready) onPick(look) else Toast.makeText(context, "This template is still coming from Google Drive", Toast.LENGTH_SHORT).show()
                }) {
                    OwnMenu(
                        onRename = { step = OwnStep.Rename(t) },
                        onShare = if (ready) { { scope.launch { shareTemplate(context, store, t) } } } else null,
                        onDelete = { step = OwnStep.Delete(t) },
                    )
                }
            }
        }
        val left = state.templates.size - shown.size
        Text(
            when {
                left > 0 && forCanvas -> "${plural(left, "template")} can't be used on an infinite canvas: only patterns that repeat."
                left > 0 -> "${plural(left, "template")} with a picture or page can't be used here, because this page shows an imported PDF."
                plainOnly -> "Save the settings on the right as your own template."
                else -> "Make one from these settings, a picture or a PDF page. To use a page you wrote yourself: open it, then ⋯ → Save page as template."
            },
            style = ui(12.5f, FontWeight.Normal).copy(lineHeight = androidx.compose.ui.unit.TextUnit(18f, androidx.compose.ui.unit.TextUnitType.Sp)), color = c.textMuted,
        )
    }

    when (val s = step) {
        null -> Unit
        is OwnStep.ChoosePage -> PdfPageDialog(s.pdf, s.pages, onPick = { page -> step = OwnStep.Name(s.name) { store.fromPdf(it, s.pdf, page) } }, onDismiss = { step = null })
        is OwnStep.Name -> RenameDialog2("Save as my template", s.suggested, confirmLabel = "Save", onDismiss = { step = null }, onRename = { name ->
            work("Making the template…", "The template can't be made.") {
                val t = withContext(NonCancellable) { s.make(name) }
                if (usable(t)) onPick(lookOf(t))
            }
        })
        is OwnStep.Rename -> RenameDialog2("Rename template", s.t.name, onRename = { store.rename(s.t.id, it); step = null }, onDismiss = { step = null })
        is OwnStep.Delete -> DeleteDialog2("Delete “${s.t.name}”?", "Pages that use it keep it. This can't be undone.", onDelete = { store.delete(s.t.id); step = null }, onDismiss = { step = null })
        is OwnStep.Working -> OiDialog(onDismiss = {}, width = 380.dp) { DlgProgress(s.text) }
        is OwnStep.Problem -> OiDialog(onDismiss = { step = null }, width = 440.dp, gap = 16.dp) {
            DlgTitle("My templates")
            DlgText(s.text)
            DlgActions { DlgButton("OK", { step = null }, DlgKind.Primary, padding = PaddingValues(horizontal = 24.dp)) }
        }
    }
}

@Composable
private fun NewTile(canSaveSettings: Boolean, plainOnly: Boolean, onSettings: () -> Unit, onPicture: () -> Unit, onPdf: () -> Unit, onOpen: () -> Unit) {
    val c = Oi.colors
    var open by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(14.dp)
    Column(Modifier.width(112.dp).clip(shape).clickable { open = true }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.size(112.dp, 132.dp).clip(shape).background(c.field).border(1.dp, c.outline, shape), contentAlignment = Alignment.Center) {
            SymIcon(Sym.Add, size = 30.dp, tint = c.primary)
            OiMenu(open, { open = false }, width = 270.dp) {
                if (canSaveSettings) OiMenuItem("These settings", Sym.Tune, { open = false; onSettings() }, description = "Pattern, colours, lines and size")
                if (!plainOnly) {
                    OiMenuItem("Picture", Sym.PhotoLibrary, { open = false; onPicture() }, description = "Fills the page")
                    OiMenuItem("PDF page", Sym.PictureAsPdf, { open = false; onPdf() })
                }
                OiMenuItem("Open a template file", Sym.FolderOpen, { open = false; onOpen() }, description = "One that somebody shared")
            }
        }
        Text("New", style = ui(12.5f, FontWeight.Medium), color = c.text, maxLines = 1)
    }
}

/** ⋮ on a template of the user's own. */
@Composable
private fun OwnMenu(onRename: () -> Unit, onShare: (() -> Unit)?, onDelete: () -> Unit) {
    val c = Oi.colors
    var open by remember { mutableStateOf(false) }
    Box(Modifier.size(40.dp).clickable { open = true }, contentAlignment = Alignment.Center) {
        Box(Modifier.size(26.dp).clip(CircleShape).background(c.card), contentAlignment = Alignment.Center) {
            SymIcon(Sym.MoreVert, size = 17.dp, tint = c.text, contentDescription = "Template actions")
        }
        OiMenu(open, { open = false }, width = 200.dp) {
            OiMenuItem("Rename", Sym.Edit, { open = false; onRename() })
            if (onShare != null) OiMenuItem("Share", Sym.Share, { open = false; onShare() })
            OiMenuDivider()
            OiMenuItem("Delete", Sym.Delete, { open = false; onDelete() }, danger = true)
        }
    }
}

/** Which page of a PDF becomes the template. */
@Composable
private fun PdfPageDialog(pdf: File, pages: Int, onPick: (Int) -> Unit, onDismiss: () -> Unit) {
    val c = Oi.colors
    // Android's PDF reader opens one page at a time, and only on one thread.
    val lock = remember { Mutex() }
    val source = remember { PdfPageSource(pdf.parentFile!!) }
    DisposableEffect(Unit) { onDispose { CoroutineScope(Dispatchers.IO).launch { lock.withLock { source.close() } } } }
    OiDialog(onDismiss, width = 640.dp) {
        OiDialogTitle("Which page?")
        LazyVerticalGrid(
            GridCells.Adaptive(120.dp), Modifier.fillMaxWidth().heightIn(max = 480.dp),
            horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            items(pages) { page ->
                val picture by produceState<Bitmap?>(null, page) {
                    value = withContext(Dispatchers.IO) { lock.withLock { source.render(PdfBackground(pdf.name, page), 0.5f, maxPixels = 200_000) } }
                }
                val shape = RoundedCornerShape(12.dp)
                Column(Modifier.clip(shape).clickable { onPick(page) }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Box(Modifier.fillMaxWidth().height(150.dp).clip(shape).background(c.desk).border(1.dp, c.outline, shape).padding(8.dp), contentAlignment = Alignment.Center) {
                        picture?.let { Image(it.asImageBitmap(), null, Modifier.background(Color.White), contentScale = ContentScale.Fit) }
                    }
                    Text("${page + 1}", style = ui(12.5f, FontWeight.Medium), color = c.text)
                }
            }
        }
        OiDialogActions { OiButton("Cancel", onDismiss, kind = OiButtonKind.Text) }
    }
}

/** ⋯ → Save page as template: asks for a name; [save] writes the notebook first. */
@Composable
internal fun SavePageTemplateDialog(notebookId: String, pageId: String, save: () -> Unit, onDone: () -> Unit) {
    val context = LocalContext.current
    val app = context.applicationContext as OpeninkApp
    val scope = rememberCoroutineScope()
    var working by remember { mutableStateOf(false) }
    if (working) OiDialog(onDismiss = {}, width = 380.dp) { DlgProgress("Making the template…") }
    else RenameDialog2("Save page as template", "My page", confirmLabel = "Save", onDismiss = onDone, onRename = { name ->
        working = true
        scope.launch {
            save()
            val made = runCatching { withContext(NonCancellable) { app.templates.fromPage(name, app.notebookStore, notebookId, pageId) } }
                .onFailure { android.util.Log.w("OpeninkTemplates", "Page can't be a template", it) }
            Toast.makeText(context, if (made.isSuccess) "Saved in My templates" else "The template can't be made", Toast.LENGTH_SHORT).show()
            onDone()
        }
    })
}

private fun nameOf(context: Context, uri: Uri, fallback: String): String {
    val name = displayName(context, uri)?.substringBeforeLast('.')?.trim().orEmpty()
    // The photo picker only gives numbers.
    return if (name.none { it.isLetter() }) fallback else name.take(60)
}

/** The PDF in our own cache (one at a time), and how many pages it has. */
private fun copyPdf(context: Context, uri: Uri): Pair<File, Int> {
    val dir = File(context.cacheDir, "template").apply { deleteRecursively(); mkdirs() }
    val file = File(dir, "${System.currentTimeMillis()}.pdf")
    (context.contentResolver.openInputStream(uri) ?: throw java.io.FileNotFoundException()).use { input -> file.outputStream().use { input.copyTo(it) } }
    val pages = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { fd -> PdfRenderer(fd).use { it.pageCount } }
    require(pages > 0)
    return file to pages
}

private suspend fun shareTemplate(context: Context, store: TemplateStore, t: OwnTemplate) {
    val name = t.name.replace(Regex("[\\\\/:*?\"<>|\\n\\r\\t]"), "_").take(80)
    val file = File(File(context.cacheDir, "shared").apply { mkdirs() }, name + TemplateStore.FILE_ENDING)
    if (runCatching { store.share(t, file) }.isFailure) { Toast.makeText(context, "Couldn't prepare the template", Toast.LENGTH_SHORT).show(); return }
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "application/octet-stream"
        putExtra(Intent.EXTRA_STREAM, FileProvider.getUriForFile(context, "${context.packageName}.files", file))
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(send, "Share template"))
}
