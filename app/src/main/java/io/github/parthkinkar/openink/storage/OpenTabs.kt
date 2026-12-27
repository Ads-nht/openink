package io.github.parthkinkar.openink.storage

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * The open notebooks, as tabs. [ids] in the order they're shown; [used] the same notebooks, the one
 * used last first. Immutable: every change gives a new list.
 */
data class Tabs(val ids: List<String> = emptyList(), val used: List<String> = emptyList()) {

    /** Notebook [id] is on screen: it gets a tab at the end if it has none. Too many: the one unused for longest closes. */
    fun opened(id: String): Tabs {
        if (used.firstOrNull() == id) return this
        val recent = listOf(id) + (used - id)
        val gone = recent.drop(MAX).toSet()
        return Tabs((if (id in ids) ids else ids + id) - gone, recent - gone)
    }

    fun closed(gone: Collection<String>): Tabs = if (gone.none { it in ids }) this else gone.toSet().let { Tabs(ids - it, used - it) }

    fun onlyKept(id: String): Tabs = closed(ids - id)

    /** What to show when the tab on screen, [id], closes: the notebook used before it (null: none is left). */
    fun after(id: String): String? = used.firstOrNull { it != id }

    /** The tab [id] dragged to place [to]. */
    fun moved(id: String, to: Int): Tabs {
        if (id !in ids) return this
        val rest = ids - id
        val at = to.coerceIn(0, rest.size)
        return copy(ids = rest.take(at) + id + rest.drop(at))
    }

    fun toJson(): String = JSONObject().put("tabs", JSONArray(ids)).put("used", JSONArray(used)).toString()

    companion object {
        const val MAX = 10

        fun parse(text: String): Tabs = runCatching {
            val json = JSONObject(text)
            fun list(key: String) = json.optJSONArray(key)?.let { a -> List(a.length()) { a.getString(it) } }.orEmpty().distinct()
            val ids = list("tabs").take(MAX)
            val used = list("used").filter { it in ids }
            Tabs(ids, used + (ids - used.toSet()))
        }.getOrDefault(Tabs())
    }
}

/**
 * Keeps the [Tabs] of this tablet (`files/open_tabs.json`; never synced), so they're still there
 * after a restart. Change it on the main thread; [save] writes the file, so call that on [DiskDispatcher].
 */
class OpenTabs(private val file: File) {
    private val _state by lazy { MutableStateFlow(if (file.exists()) Tabs.parse(runCatching { file.readText() }.getOrDefault("")) else Tabs()) }
    val state: StateFlow<Tabs> by lazy { _state.asStateFlow() }

    /** Tells whether anything changed (then [save] it). */
    fun update(change: (Tabs) -> Tabs): Boolean {
        val next = change(_state.value)
        if (next == _state.value) return false
        _state.value = next
        return true
    }

    fun save() {
        val now = _state.value.toJson()
        runCatching { writeAtomically(file) { it.write(now.toByteArray()) } }
    }
}
