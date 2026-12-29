package io.github.parthkinkar.openink.lock

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Whether locked notebooks may be shown right now. One unlock opens them all, until the user leaves
 * Openink or the screen goes off. The exception: a picker Openink itself opened (to add a picture,
 * say) leaves them open for [MAX_AWAY_MS], or its result would come back to a closed notebook.
 */
class LockSession(private val now: () -> Long) {
    private val _unlocked = MutableStateFlow(false)
    val unlocked: StateFlow<Boolean> = _unlocked.asStateFlow()

    private var awaitingResult = false
    private var leftAt = 0L

    fun unlock() { _unlocked.value = true }

    fun lock() { _unlocked.value = false; awaitingResult = false }

    /** Openink opened another app's screen and waits for its answer. */
    fun awaitResult() { awaitingResult = true }

    /** Openink is no longer visible. */
    fun left() { if (awaitingResult) leftAt = now() else lock() }

    /** Openink is visible again. */
    fun returned() { if (awaitingResult && leftAt > 0 && now() - leftAt > MAX_AWAY_MS) lock() }

    /** The user is back in Openink, and any answer has arrived. */
    fun resumed() { awaitingResult = false; leftAt = 0 }

    companion object {
        const val MAX_AWAY_MS = 2 * 60 * 1000L
    }
}
