package io.github.parthkinkar.openink

import android.view.MotionEvent

/**
 * The S Pen's button on older Samsung software (seen on Android 13). While it's held, the pen's
 * touches come with Samsung's own actions, 211 to 214, instead of the normal ones. Views are only
 * given a touch that starts with ACTION_DOWN, so the page would never see it: nothing is erased or
 * drawn. [dispatch] passes such touches on as normal ones with the pen's button pressed.
 */
class SamsungPen {
    private val rules = SamsungPenRules()

    /** Hands [event] to [next], translated if needed; every other touch goes through unchanged. */
    fun dispatch(event: MotionEvent, next: (MotionEvent) -> Boolean): Boolean {
        val stylus = event.getToolType(0).let { it == MotionEvent.TOOL_TYPE_STYLUS || it == MotionEvent.TOOL_TYPE_ERASER }
        val action = rules.actionFor(event.actionMasked, stylus)
        if (action == event.actionMasked) return next(event)
        val normal = normal(event, action)
        return next(normal).also { normal.recycle() }
    }

    /** The pen is hovering, so no touch of it is open any more. */
    fun hovering() = rules.hovering()

    /** [event] with the normal [action], all its in-between samples kept. */
    private fun normal(event: MotionEvent, action: Int): MotionEvent {
        val pointers = event.pointerCount
        val props = Array(pointers) { i -> MotionEvent.PointerProperties().also { event.getPointerProperties(i, it) } }
        // Built in screen coordinates and then moved, so getRawX stays right in a split screen.
        val dx = event.rawX - event.x
        val dy = event.rawY - event.y
        fun coords(h: Int) = Array(pointers) { i ->
            MotionEvent.PointerCoords().also {
                if (h < event.historySize) event.getHistoricalPointerCoords(i, h, it) else event.getPointerCoords(i, it)
                it.x += dx
                it.y += dy
            }
        }
        fun time(h: Int) = if (h < event.historySize) event.getHistoricalEventTime(h) else event.eventTime
        val button = if (SamsungPenRules.isSamsung(event.actionMasked)) MotionEvent.BUTTON_STYLUS_PRIMARY else 0
        val buttons = event.buttonState or button
        val result = MotionEvent.obtain(
            event.downTime, time(0), action, pointers, props, coords(0),
            event.metaState, buttons, event.xPrecision, event.yPrecision,
            event.deviceId, event.edgeFlags, event.source, event.flags,
        )
        for (h in 1..event.historySize) result.addBatch(time(h), coords(h), event.metaState)
        result.offsetLocation(-dx, -dy)
        return result
    }
}

/** The normal action for each of Samsung's (plain numbers in and out: unit-tested). */
class SamsungPenRules {
    private var penDown = false
    private var buttonTouch = false

    /**
     * The action to pass on for [action]. Pressing or letting go of the button while the pen is down
     * starts a new touch without ending the old one; that counts as moving on, so a stroke stays what
     * it began as, like with other pens, and a slip of the finger doesn't erase what was just written.
     */
    fun actionFor(action: Int, stylus: Boolean): Int {
        val samsung = isSamsung(action)
        val normal = normalAction(action)
        when (normal) {
            MotionEvent.ACTION_DOWN -> {
                val goesOn = penDown && stylus && (samsung || buttonTouch)
                buttonTouch = samsung || (goesOn && buttonTouch)
                penDown = stylus
                if (goesOn) return MotionEvent.ACTION_MOVE
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> penDown = false
        }
        return normal
    }

    fun hovering() { penDown = false }

    companion object {
        private const val DOWN = 211
        private const val UP = 212
        private const val MOVE = 213
        private const val CANCEL = 214

        fun isSamsung(action: Int) = action in DOWN..CANCEL

        /** The normal action [action] stands for; normal ones stay as they are. */
        fun normalAction(action: Int) = when (action) {
            DOWN -> MotionEvent.ACTION_DOWN
            UP -> MotionEvent.ACTION_UP
            MOVE -> MotionEvent.ACTION_MOVE
            CANCEL -> MotionEvent.ACTION_CANCEL
            else -> action
        }
    }
}
