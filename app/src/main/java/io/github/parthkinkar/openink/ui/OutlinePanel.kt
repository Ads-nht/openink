package io.github.parthkinkar.openink.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.parthkinkar.openink.canvas.OutlineEntry
import io.github.parthkinkar.openink.canvas.OutlineLine
import io.github.parthkinkar.openink.canvas.PagedCanvasView
import io.github.parthkinkar.openink.canvas.PdfOutline
import io.github.parthkinkar.openink.model.Page
import kotlinx.coroutines.withContext

/** "Pages (12) | Outline" in the place of the Pages panel's title. */
@Composable
fun PagesOutlineSwitch(pageCount: Int, outline: Boolean, onOutline: (Boolean) -> Unit) {
    val c = Oi.colors
    Row(
        Modifier.height(40.dp).clip(RoundedCornerShape(20.dp)).background(c.field).padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for (value in listOf(false, true)) {
            val on = value == outline
            Box(
                Modifier.height(32.dp).clip(RoundedCornerShape(16.dp))
                    .background(if (on) c.primarySoft else Color.Transparent)
                    .clickable { onOutline(value) }.padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(if (value) "Outline" else "Pages ($pageCount)", style = OiType.Button, color = if (on) c.onPrimarySoft else c.textMuted, maxLines = 1)
            }
        }
    }
}

/**
 * The outline of the notebook's PDFs, with the user's own bookmarks among the chapters. It opens at
 * the section in view; [onOpen] gets the page (0-based) and the height on it (null: the page).
 */
@Composable
fun OutlineList(canvas: PagedCanvasView, outline: List<OutlineEntry>, pages: List<Page>, onOpen: (Int, Float?) -> Unit) {
    val c = Oi.colors
    val rows = remember(outline) { PdfOutline.rows(outline) }
    val current = remember(rows) { canvas.readingPlace().let { (page, y) -> PdfOutline.current(rows, page, y) } }
    var open by remember(rows) { mutableStateOf(PdfOutline.openAt(rows, current)) }
    var query by remember { mutableStateOf("") }
    val searching = query.isNotBlank()
    val bookmarks = remember(pages) {
        pages.mapIndexedNotNull { i, page -> if (page.bookmarked) i to page.bookmarkName.ifBlank { "Bookmark" } else null }
    }
    val visible = remember(rows, open) { PdfOutline.visible(rows, open) }
    val here = remember(visible) { PdfOutline.currentShown(rows, visible, current) }
    val lines = remember(visible, bookmarks, query) {
        if (searching) PdfOutline.lines(rows, bookmarks).filter { PdfOutline.matches(it.title, query) } else PdfOutline.lines(visible, bookmarks)
    }
    val list = rememberLazyListState((lines.indexOfFirst { it.row?.id == here } - 3).coerceAtLeast(0))
    LaunchedEffect(searching) { if (searching) list.scrollToItem(0) }

    Column(Modifier.fillMaxSize()) {
        OiSearchField(query, { query = it }, "Search chapters and sections", Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 14.dp))
        if (lines.isEmpty()) {
            Text(
                "Nothing in the outline matches \"${query.trim()}\"",
                style = OiType.Body, color = c.textMuted, modifier = Modifier.padding(horizontal = 24.dp, vertical = 24.dp),
            )
        }
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            state = list,
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 24.dp),
        ) {
            itemsIndexed(lines) { _, line ->
                OutlineLineRow(
                    canvas, line,
                    pageId = pages.getOrNull(line.page)?.id,
                    current = line.row != null && line.row.id == (if (searching) current else here),
                    open = line.row != null && line.row.id in open,
                    path = if (searching && line.row != null) PdfOutline.path(rows, line.row.id) else "",
                    foldable = !searching,
                    onFold = { line.row?.let { open = if (it.id in open) open - it.id else open + it.id } },
                    onOpen = { onOpen(line.page, line.row?.y) },
                )
            }
        }
    }
}

@Composable
private fun OutlineLineRow(
    canvas: PagedCanvasView, line: OutlineLine, pageId: String?, current: Boolean, open: Boolean, path: String,
    foldable: Boolean, onFold: () -> Unit, onOpen: () -> Unit,
) {
    val c = Oi.colors
    val shape = RoundedCornerShape(12.dp)
    val top = line.depth == 0 && line.row != null
    Row(
        Modifier.fillMaxWidth().heightIn(min = 46.dp).clip(shape)
            .background(if (current) c.primarySoft else Color.Transparent)
            .stylusPreview("Page ${line.page + 1}") {
                val job = pageId?.let(canvas::pageThumbnailJob) ?: return@stylusPreview null
                val style = canvas.pageList().getOrNull(line.page)?.style ?: return@stylusPreview null
                val width = hoverPreviewWidth(style.width, style.height)
                if (width == 0) null else withContext(thumbnailThread) { job(thumbnailRenderer, width).asImageBitmap() }
            }
            .clickable(onClick = onOpen)
            .padding(start = if (foldable) 22.dp * minOf(line.depth, 8) else 0.dp, end = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        when {
            line.row == null -> Box(Modifier.size(44.dp), contentAlignment = Alignment.Center) {
                SymIcon(Sym.Bookmark, size = 18.dp, tint = c.primary, filled = true, contentDescription = "Bookmark")
            }
            foldable && line.row.hasChildren -> Box(Modifier.size(44.dp).clip(CircleShape).clickable(onClick = onFold), contentAlignment = Alignment.Center) {
                SymIcon(if (open) Sym.ExpandMore else Sym.ChevronRight, size = 22.dp, tint = if (current) c.onPrimarySoft else c.textMuted, contentDescription = if (open) "Fold" else "Unfold")
            }
            else -> Spacer(Modifier.width(if (foldable) 44.dp else 14.dp))
        }
        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
            Text(
                line.title,
                style = OiType.Label.copy(fontWeight = if (top || current) FontWeight.SemiBold else FontWeight.Normal),
                color = if (current) c.onPrimarySoft else c.text,
                maxLines = 2, overflow = TextOverflow.Ellipsis,
            )
            if (path.isNotEmpty()) Text(path, style = OiType.Meta, color = c.textMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.width(12.dp))
        Text("${line.page + 1}", style = OiType.Meta.copy(fontSize = 13.sp), color = if (current) c.onPrimarySoft else c.textMuted)
    }
}
