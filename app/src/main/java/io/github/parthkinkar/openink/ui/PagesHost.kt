package io.github.parthkinkar.openink.ui

import android.content.Context
import android.view.MotionEvent
import android.widget.FrameLayout
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.PointerInputModifierNode
import androidx.compose.ui.unit.IntSize

/**
 * Holds the pages of the editor. When a hovering pen moves from the page onto a bar lying over it,
 * Compose hands the view one more HOVER_MOVE instead of a HOVER_EXIT, so the page would think the
 * pen is still there. [tellsWhenPenLeaves] notices it, and the pages get the HOVER_EXIT.
 */
class PagesHost(context: Context) : FrameLayout(context) {
    internal var penLeft = false

    override fun dispatchHoverEvent(event: MotionEvent): Boolean {
        if (!penLeft || event.actionMasked == MotionEvent.ACTION_HOVER_EXIT) return super.dispatchHoverEvent(event)
        val exit = MotionEvent.obtain(event).apply { action = MotionEvent.ACTION_HOVER_EXIT }
        return super.dispatchHoverEvent(exit).also { exit.recycle() }
    }
}

/** For the [PagesHost]'s AndroidView. A plain node, not `pointerInput`: it sees every pen movement, so it must cost nothing. */
internal fun Modifier.tellsWhenPenLeaves(host: PagesHost): Modifier = this then PenLeavesElement(host)

private data class PenLeavesElement(val host: PagesHost) : ModifierNodeElement<PenLeavesNode>() {
    override fun create() = PenLeavesNode(host)
    override fun update(node: PenLeavesNode) { node.host = host }
}

private class PenLeavesNode(var host: PagesHost) : Modifier.Node(), PointerInputModifierNode {
    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) {
        if (pass == PointerEventPass.Initial) host.penLeft = pointerEvent.type == PointerEventType.Exit
    }

    override fun onCancelPointerInput() {}
}
