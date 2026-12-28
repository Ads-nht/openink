package io.github.parthkinkar.openink.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.parthkinkar.openink.canvas.FastScroll
import io.github.parthkinkar.openink.canvas.OutlineRow
import io.github.parthkinkar.openink.canvas.PagedCanvasView
import io.github.parthkinkar.openink.canvas.PdfOutline
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

internal const val FastScrollHint = "A handle at the edge while you scroll, from ${FastScroll.MIN_PAGES} pages on. Drag it to fly through a long notebook or PDF."

private const val HANDLE_VISIBLE_MS = 2000L
private val HandleHeight = 60.dp

/**
 * The handle at the edge that flies through a long notebook. It shows for two seconds after
 * scrolling ([scrollTick]) and while it's dragged, then with the page number, the chapter of a PDF
 * and marks for the bookmarked pages. [modifier] is the edge it may use, clear of the bars.
 */
@Composable
internal fun FastScrollHandle(
    canvas: PagedCanvasView,
    scrollTick: Int,
    /** Read here, so the handle follows every scroll. */
    viewportTick: () -> Int,
    left: Boolean,
    onStart: () -> Unit,
    onEnd: () -> Unit,
    modifier: Modifier,
) {
    val c = Oi.colors
    var recent by remember { mutableStateOf(false) }
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(scrollTick, dragging) {
        if (scrollTick == 0) return@LaunchedEffect
        recent = true
        if (!dragging) {
            delay(HANDLE_VISIBLE_MS)
            recent = false
        }
    }
    // Read from the files when the handle is first dragged.
    var chapters by remember(canvas) { mutableStateOf<List<OutlineRow>>(emptyList()) }
    LaunchedEffect(canvas, dragging) {
        if (!dragging) return@LaunchedEffect
        val dir = canvas.assetsDir ?: return@LaunchedEffect
        val pages = canvas.pageList()
        chapters = withContext(Dispatchers.IO) { PdfOutline.rows(PdfOutline.ofPages(dir, pages)) }
    }
    val start by rememberUpdatedState(onStart)
    val end by rememberUpdatedState(onEnd)
    val side = if (left) Alignment.TopStart else Alignment.TopEnd

    AnimatedVisibility(visible = recent || dragging, enter = fadeIn(), exit = fadeOut(), modifier = modifier) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val density = LocalDensity.current
            val track = constraints.maxHeight.toFloat()
            val handle = with(density) { HandleHeight.toPx() }
            val share = viewportTick().let { canvas.scrollShare() }
            if (share == null || track < handle * 2 || canvas.pageCount() < FastScroll.MIN_PAGES) return@BoxWithConstraints
            val top = FastScroll.handleTop(share, track, handle)

            if (dragging) {
                val marks = canvas.bookmarkShares()
                Canvas(Modifier.align(side).padding(horizontal = 9.dp).fillMaxHeight().width(12.dp)) // behind the handle's middle
                 {
                    val line = 3.dp.toPx()
                    drawRoundRect(c.outline, Offset((size.width - line) / 2, 0f), Size(line, size.height), CornerRadius(line))
                    for (m in marks) {
                        val y = FastScroll.handleTop(m, track, handle) + handle / 2
                        drawRoundRect(BookmarkRed, Offset(0f, y - line / 2), Size(size.width, line), CornerRadius(line))
                    }
                }
                Box(
                    Modifier.align(side).absoluteOffset { IntOffset(if (left) 44.dp.roundToPx() else -44.dp.roundToPx(), top.roundToInt()) }.height(HandleHeight),
                    contentAlignment = Alignment.Center,
                ) {
                    FloatingSurface(16.dp) {
                        Column(Modifier.padding(horizontal = 16.dp, vertical = 9.dp), horizontalAlignment = if (left) Alignment.Start else Alignment.End) {
                            Text("${canvas.currentPageIndex() + 1} / ${canvas.pageCount()}", style = OiType.LabelStrong, color = c.text, maxLines = 1)
                            val chapter = remember(chapters, canvas.readingPlace()) {
                                val (page, y) = canvas.readingPlace()
                                PdfOutline.chapter(chapters, PdfOutline.current(chapters, page, y))?.title
                            }
                            if (!chapter.isNullOrBlank()) Text(
                                chapter, style = OiType.Meta.copy(lineHeight = 16.sp), color = c.textMuted,
                                maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.widthIn(max = 280.dp),
                            )
                        }
                    }
                }
            }

            // Places are taken from the edge, not from the handle, which moves along with the finger.
            var edge by remember { mutableStateOf<LayoutCoordinates?>(null) }
            var own by remember { mutableStateOf<LayoutCoordinates?>(null) }
            val length by rememberUpdatedState(track)
            Box(Modifier.fillMaxSize().onGloballyPositioned { edge = it })
            Box(
                Modifier.align(side).absoluteOffset { IntOffset(0, top.roundToInt()) }
                    .size(44.dp, HandleHeight)
                    .systemGestureExclusion()
                    .onGloballyPositioned { own = it }
                    .pointerInput(canvas) {
                        fun along(at: Offset): Float? {
                            val e = edge?.takeIf { it.isAttached } ?: return null
                            val o = own?.takeIf { it.isAttached } ?: return null
                            return e.localPositionOf(o, at).y
                        }
                        awaitEachGesture {
                            val down = awaitFirstDown()
                            down.consume()
                            val grip = down.position.y
                            start()
                            dragging = true
                            try {
                                while (true) {
                                    val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                                    change.consume()
                                    if (!change.pressed) break
                                    along(change.position)?.let { canvas.scrollToShare(FastScroll.shareAt(it, grip, length, handle)) }
                                }
                            } finally {
                                dragging = false
                                end()
                            }
                        }
                    }
                    .semantics { contentDescription = "Fast scroll" },
                contentAlignment = if (left) Alignment.CenterStart else Alignment.CenterEnd,
            ) {
                val shape = RoundedCornerShape(15.dp)
                Box(
                    Modifier.size(30.dp, HandleHeight - 4.dp)
                        .shadow(8.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
                        .clip(shape)
                        .background(if (dragging) c.primarySoft else c.card)
                        .border(1.dp, if (dragging) c.primary else c.outline, shape),
                    contentAlignment = Alignment.Center,
                ) { SymIcon(Sym.SwapVert, size = 20.dp, tint = if (dragging) c.onPrimarySoft else c.textMuted) }
            }
        }
    }
}
