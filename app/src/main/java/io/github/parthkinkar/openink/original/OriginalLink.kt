package io.github.parthkinkar.openink.original

import org.json.JSONArray
import org.json.JSONObject

/** Why Openink doesn't save into a notebook's original PDF at the moment. */
enum class Problem {
    /** Another app changed the file since Openink last saved or read it. */
    CHANGED,
    /** The file is gone, or Android no longer lets Openink write to it. */
    NO_ACCESS,
    /** Writing failed; it's tried again. */
    FAILED,
}

/**
 * A notebook and the PDF file its writing is saved into. This tablet only: another one can't reach
 * the file. The untouched PDF is [asset] in the notebook's assets, [baseSize] bytes long.
 */
data class OriginalLink(
    val notebookId: String,
    val uri: String,
    val name: String,
    val asset: String,
    val baseSize: Long,
    /** SHA-256 of the file as Openink left it: another one means that another app changed it. */
    val hash: String,
    /** The file's size and date then ("" = unknown), to spare reading it all. */
    val seen: String = "",
    /** The notebook's modifiedAt that is in the file. */
    val stamp: Long,
    /** A write was begun and not finished: whatever is in the file now is ours. */
    val writing: Boolean = false,
    /** When Openink last wrote into the file (0 = not yet). */
    val savedAt: Long = 0,
    val problem: Problem? = null,
) {
    /** Whether the notebook has something the file doesn't, that may be written without asking. */
    fun due(modifiedAt: Long) = (modifiedAt != stamp || writing) && problem != Problem.CHANGED && problem != Problem.NO_ACCESS

    fun toJson(): JSONObject = JSONObject().put("notebook", notebookId).put("uri", uri).put("name", name).put("asset", asset)
        .put("baseSize", baseSize).put("hash", hash).put("seen", seen).put("stamp", stamp).put("writing", writing).put("savedAt", savedAt)
        .put("problem", problem?.name ?: "")

    companion object {
        fun parse(o: JSONObject) = OriginalLink(
            o.getString("notebook"), o.getString("uri"), o.optString("name"), o.getString("asset"), o.getLong("baseSize"), o.getString("hash"),
            o.optString("seen"), o.optLong("stamp"), o.optBoolean("writing"), o.optLong("savedAt"),
            Problem.entries.firstOrNull { it.name == o.optString("problem") },
        )

        fun toJson(links: Collection<OriginalLink>) = JSONObject().put("links", JSONArray(links.map { it.toJson() })).toString()

        /** One damaged entry doesn't take the others along. */
        fun parseAll(text: String): Map<String, OriginalLink> {
            val list = JSONObject(text).getJSONArray("links")
            return (0 until list.length()).mapNotNull { i -> runCatching { parse(list.getJSONObject(i)) }.getOrNull() }.associateBy { it.notebookId }
        }
    }
}
