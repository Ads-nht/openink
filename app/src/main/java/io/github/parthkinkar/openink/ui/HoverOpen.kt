package io.github.parthkinkar.openink.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import io.github.parthkinkar.openink.OpeninkApp
import io.github.parthkinkar.openink.model.NotebookMeta
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The parts of the hover area: where the button is ([BAR], the whole bar it sits in), and what opened. */
internal enum class HoverArea { BAR, OPENED }

/**
 * Something that opens while the pen rests over a button. [T] says which button ([shown]; null:
 * nothing is open). The bar the button sits in and what opened are one area: while the pen is
 * anywhere in it, it stays; [closeMs] after the pen has left it, it closes. Coming back in that time
 * keeps it. It never closes while [busy] (a card opened from it).
 */
internal class HoverOpen<T : Any>(
    private val scope: CoroutineScope,
    private val closeMs: Long = 1000,
    private val busy: () -> Boolean = { false },
    private val delayMs: () -> Long,
) {
    var shown by mutableStateOf<T?>(null)
        private set
    /** Where the pen is. The parts may be different windows, so one can tell of the pen coming before the other tells of it leaving. */
    private val areas = mutableSetOf<HoverArea>()
    private var overButton: T? = null
    private var opening: Job? = null
    private var closing: Job? = null

    /** The pen is over button [key]. Moving on from one to the next is quicker than the first time. */
    fun over(key: T) {
        overButton = key
        opening?.cancel()
        opening = scope.launch {
            delay(if (shown == null) delayMs() else minOf(delayMs(), NEXT_MS))
            shown = key
        }
    }

    fun left(key: T) {
        if (overButton != key) return // it's over the next one already
        overButton = null
        opening?.cancel()
    }

    fun enter(area: HoverArea) {
        areas += area
        closing?.cancel()
        if (area == HoverArea.OPENED) opening?.cancel()
    }

    /** The pen left [area]: for the other part, for elsewhere, or lifted away. */
    fun leave(area: HoverArea) {
        areas -= area
        closeUnlessBack()
    }

    /** The pen hovers over the page, so it's in none of the parts (told again and again). */
    fun pageSeen() {
        areas.clear()
        closeUnlessBack()
    }

    fun close() {
        opening?.cancel()
        closing?.cancel()
        shown = null
    }

    private fun closeUnlessBack() {
        if (shown == null || areas.isNotEmpty() || closing?.isActive == true) return
        closing = scope.launch {
            delay(closeMs)
            while (busy()) { while (busy()) delay(100); delay(closeMs) }
            close()
        }
    }

    private companion object {
        /** Long enough to cross other buttons on the way to what opened. */
        const val NEXT_MS = 350L
    }
}

/**
 * Tells when a pen, hovering or touching, comes over this and when it leaves or is lifted off, and
 * when anything presses it. With [fingers], a finger touching it counts as well. Takes nothing away
 * from it.
 */
@Composable
internal fun Modifier.penHover(onOver: () -> Unit, onLeft: () -> Unit, fingers: Boolean = false, onPress: () -> Unit = {}): Modifier {
    val nowOver by rememberUpdatedState(onOver)
    val nowLeft by rememberUpdatedState(onLeft)
    val nowPress by rememberUpdatedState(onPress)
    return pointerInput(fingers) {
        var over = false
        fun come() { if (!over) { over = true; nowOver() } }
        fun leave() { if (over) { over = false; nowLeft() } }
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                val pen = event.changes.any { it.type == PointerType.Stylus || it.type == PointerType.Eraser }
                when (event.type) {
                    PointerEventType.Enter, PointerEventType.Move -> if (pen) come()
                    PointerEventType.Press -> { if (pen || fingers) come(); nowPress() }
                    // A pen that still hovers after a tap comes over it again at once; one that
                    // was lifted away says nothing more.
                    PointerEventType.Release -> if (event.changes.none { it.pressed }) leave()
                    PointerEventType.Exit -> if (event.changes.none { it.pressed }) leave()
                }
            }
        }
    }
}

/**
 * Recent and all notebooks under a hovered Back button; a tap opens one. It doesn't take the
 * focus, so Back itself can still be tapped.
 */
@Composable
internal fun NotebooksPeek(currentId: String, hover: HoverOpen<Unit>, onPick: (String) -> Unit) {
    val density = LocalDensity.current
    val place = remember(density) {
        object : PopupPositionProvider {
            override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize) =
                IntOffset(anchorBounds.left - with(density) { SideRoom.roundToPx() }, anchorBounds.bottom)
        }
    }
    Popup(place, onDismissRequest = hover::close, properties = PopupProperties(focusable = false)) {
        NotebooksCard(
            currentId,
            Modifier.penHover(onOver = { hover.enter(HoverArea.OPENED) }, onLeft = { hover.leave(HoverArea.OPENED) }, fingers = true),
        ) { hover.close(); if (it != currentId) onPick(it) }
    }
}

/** The same notebooks under a tapped button, or above it at the bottom of the screen. [alsoOpen]: another one that is on screen already. */
@Composable
internal fun NotebooksPicker(currentId: String, alsoOpen: String? = null, onDismiss: () -> Unit, onPick: (String) -> Unit) {
    val density = LocalDensity.current
    val place = remember(density) {
        object : PopupPositionProvider {
            override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
                val left = anchorBounds.left - with(density) { SideRoom.roundToPx() }
                return IntOffset(left.coerceIn(0, maxOf(0, windowSize.width - popupContentSize.width)), if (anchorBounds.bottom + popupContentSize.height <= windowSize.height) anchorBounds.bottom else maxOf(0, anchorBounds.top - popupContentSize.height))
            }
        }
    }
    Popup(place, onDismissRequest = onDismiss, properties = PopupProperties(focusable = true)) {
        NotebooksCard(currentId, alsoOpen = alsoOpen) { onDismiss(); if (it != currentId && it != alsoOpen) onPick(it) }
    }
}

/** Recent / All notebooks, as pictures to tap. */
@Composable
private fun NotebooksCard(currentId: String, modifier: Modifier = Modifier, alsoOpen: String? = null, onTap: (String) -> Unit) {
    val app = LocalContext.current.applicationContext as OpeninkApp
    val library by app.library.state.collectAsState()
    val settings by app.settings.state.collectAsState()
    var tab by remember { mutableIntStateOf(0) }
    val recent = settings.recentNotebooks.filter { it != currentId && it != alsoOpen }.mapNotNull { library.notebook(it) }.take(9)
    val shown = if (tab == 0) recent else remember(library.notebooks) { library.notebooks.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.title }) }
    val c = Oi.colors
    val shape = RoundedCornerShape(24.dp)
    Column(
        modifier.padding(start = SideRoom, end = SideRoom, top = 8.dp, bottom = SideRoom).width(452.dp)
            .shadow(18.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
            .clip(shape).background(c.card).border(1.dp, c.outline, shape).padding(top = 14.dp),
    ) {
        Box(Modifier.padding(horizontal = 14.dp).fillMaxWidth()) {
            SettingsSegmented(listOf("Recent", "All notebooks"), tab, 13.5f) { tab = it }
        }
        if (shown.isEmpty()) {
            Text("No other notebooks yet", style = OiType.Body, color = c.textMuted, modifier = Modifier.padding(18.dp))
        } else key(tab) {
            LazyVerticalGrid(
                GridCells.Fixed(3),
                Modifier.fillMaxWidth().then(if (shown.size > 6) Modifier.height(430.dp) else Modifier.height(if (shown.size > 3) 408.dp else 216.dp)),
                contentPadding = PaddingValues(14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(shown, key = { it.id }) { n -> PeekCell(n, n.id == currentId || n.id == alsoOpen) { onTap(n.id) } }
            }
        }
    }
}

private val SideRoom = 24.dp

@Composable
private fun PeekCell(notebook: NotebookMeta, current: Boolean, onClick: () -> Unit) {
    val c = Oi.colors
    val shape = RoundedCornerShape(14.dp)
    val cover = notebookThumbnail(notebook)
    Column(Modifier.clip(shape).clickable(onClick = onClick).padding(4.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Box(
            Modifier.fillMaxWidth().height(128.dp).clip(RoundedCornerShape(12.dp)).background(c.desk)
                .border(if (current) 2.dp else 1.dp, if (current) c.primary else c.outline, RoundedCornerShape(12.dp)).padding(8.dp),
            contentAlignment = Alignment.Center,
        ) {
            if (lockedInLibrary(notebook)) SymIcon(Sym.Lock, size = 28.dp, tint = c.textMuted, contentDescription = "Locked")
            cover?.let { Image(it, null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize()) }
        }
        Text(notebook.title.ifBlank { "Untitled" }, style = OiType.Label.copy(fontSize = 13.sp), color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(if (current) "Open now" else notebookMetaLabel(notebook), style = OiType.Meta.copy(fontSize = 11.5.sp), color = if (current) c.primary else c.textMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
