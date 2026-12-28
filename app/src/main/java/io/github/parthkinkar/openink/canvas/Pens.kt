package io.github.parthkinkar.openink.canvas

import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

/**
 * The pens the pen tool can draw with. Each has its own colour and widths ([kind]).
 * [key] is saved in page files: never change one. Older app versions show an unknown pen as the ballpoint.
 */
enum class PenType(val label: String, val hint: String, val kind: WidthKind, val key: String) {
    BALLPOINT("Ballpoint", "Even lines for every day", WidthKind.PEN, "pen"),
    FOUNTAIN("Fountain", "Livelier lines, fine ends", WidthKind.FOUNTAIN, "fountain"),
    CALLIGRAPHY("Calligraphy", "Flat nib, thick and thin", WidthKind.CALLIGRAPHY, "calligraphy"),
    BRUSH("Brush", "Hair-thin to very thick", WidthKind.BRUSH, "brush");

    /** The width that looks like [width] of the pen [from] (its middle preset becomes this one's). */
    fun widthFrom(from: PenType, width: Float): Float = width * kind.defaults[1] / from.kind.defaults[1]

    /** The pressure level it starts with. A real flat nib hardly reacts to pressure. */
    val startPressure: Int get() = if (this == CALLIGRAPHY) 0 else PenPressure.NORMAL
}

/** How much the width follows the pen's pressure: 0 (not at all) to [MAX]; [NORMAL] is each pen's usual feel. */
object PenPressure {
    const val MAX = 10
    const val NORMAL = 5

    /** The width goes from [thin] to [thick] times the chosen one while the pressure goes [from] .. [to]. */
    data class Range(val from: Float, val to: Float, val thin: Float, val thick: Float)

    /**
     * [level] below normal: the same pressures change the width less. Above: more, and sooner, since
     * Ink allows at most twice the width. Normal handwriting (about 0.4) keeps about the chosen width.
     */
    fun range(type: PenType, level: Int): Range? {
        if (level <= 0) return null
        val (normal, strong) = when (type) {
            // The ballpoint's normal range was there first: writing in released versions depends on it.
            PenType.BALLPOINT -> Range(0f, 1f, 0.3f, 1.5f) to Range(0.15f, 0.8f, 0.05f, 2f)
            PenType.FOUNTAIN -> Range(0f, 0.9f, 0.3f, 1.9f) to Range(0.15f, 0.6f, 0.05f, 2f)
            PenType.CALLIGRAPHY -> Range(0f, 0.9f, 0.55f, 1.55f) to Range(0.1f, 0.7f, 0.1f, 1.9f)
            PenType.BRUSH -> Range(0.03f, 0.85f, 0.08f, 2.1f) to Range(0.15f, 0.65f, 0.03f, 2.1f)
        }
        if (level == NORMAL) return normal
        if (level < NORMAL) {
            val k = level / NORMAL.toFloat()
            return normal.copy(thin = 1 + (normal.thin - 1) * k, thick = 1 + (normal.thick - 1) * k)
        }
        val k = (level.coerceAtMost(MAX) - NORMAL) / (MAX - NORMAL).toFloat()
        fun mix(a: Float, b: Float) = a + (b - a) * k
        return Range(mix(normal.from, strong.from), mix(normal.to, strong.to), mix(normal.thin, strong.thin), mix(normal.thick, strong.thick))
    }
}

/** Everything that makes one pen's ink look as it does, apart from colour and width; saved with each stroke as [key]. */
data class PenSpec(
    val type: PenType = PenType.BALLPOINT,
    /** Ballpoint only. */
    val lineStyle: LineStyle = LineStyle.SOLID,
    val pressure: Int = type.startPressure,
    /** Calligraphy only. */
    val nibAngle: Int = NibAngle.DEFAULT,
) {
    /** Without what its pen doesn't use, so two that draw the same are equal. */
    fun clean() = PenSpec(
        type, if (type == PenType.BALLPOINT) lineStyle else LineStyle.SOLID, pressure.coerceIn(0, PenPressure.MAX),
        if (type == PenType.CALLIGRAPHY) NibAngle.normal(nibAngle) else NibAngle.DEFAULT,
    )

    /** "pen", "pen-dashed-even", "fountain-p7", "calligraphy-45": saved in page files, never change them. */
    val key: String
        get() {
            val name = when (type) {
                PenType.BALLPOINT -> LINE_KEYS.getValue(lineStyle)
                PenType.CALLIGRAPHY -> NibAngle.key(nibAngle)
                else -> type.key
            }
            return name + when {
                pressure == type.startPressure -> ""
                type == PenType.BALLPOINT && pressure == 0 -> EVEN
                else -> "-p$pressure"
            }
        }

    companion object {
        private const val EVEN = "-even"
        private val LINE_KEYS = mapOf(
            LineStyle.SOLID to "pen", LineStyle.DASHED to "pen-dashed",
            LineStyle.LONG_DASH to "pen-longdash", LineStyle.DOTTED to "pen-dotted",
        )
        private val LEVEL = Regex("^(.*)-p(\\d{1,2})$")

        /** Names this version doesn't know are read as the plain ballpoint. */
        fun ofKey(key: String): PenSpec {
            val level = LEVEL.matchEntire(key)
            val name = level?.groupValues?.get(1) ?: key.removeSuffix(EVEN)
            val nib = NibAngle.ofKey(name)
            val style = LINE_KEYS.entries.firstOrNull { it.value == name }?.key
            val spec = when {
                nib != null -> PenSpec(PenType.CALLIGRAPHY, nibAngle = nib)
                name == PenType.FOUNTAIN.key -> PenSpec(PenType.FOUNTAIN)
                name == PenType.BRUSH.key -> PenSpec(PenType.BRUSH)
                style != null -> PenSpec(lineStyle = style)
                else -> return PenSpec()
            }
            return when {
                level != null -> spec.copy(pressure = level.groupValues[2].toInt())
                key.endsWith(EVEN) -> spec.copy(pressure = 0)
                else -> spec
            }.clean()
        }
    }
}

/** The calligraphy pen's nib: whole degrees from 0 (flat) up to 179, turning anticlockwise. */
object NibAngle {
    const val DEFAULT = 45
    /** The slider goes from 0 to this in steps of [STEP]; half a turn further is the same nib again. */
    const val MAX = 175
    const val STEP = 5

    fun normal(degrees: Int): Int = ((degrees % 180) + 180) % 180

    /** The nib after its writing was turned by [clockwise] degrees, so turned letters keep their look. */
    fun turned(angle: Int, clockwise: Float): Int = normal((angle - clockwise).roundToInt())

    /** The nib after its writing was flipped, left to right or top to bottom (the same nib either way). */
    fun mirrored(angle: Int): Int = normal(-angle)

    fun key(angle: Int) = "${PenType.CALLIGRAPHY.key}-${normal(angle)}"

    /** The angle in a saved key ("calligraphy-45"), or null if it's another pen's. */
    fun ofKey(key: String): Int? {
        if (!key.startsWith(PenType.CALLIGRAPHY.key)) return null
        return normal(key.removePrefix(PenType.CALLIGRAPHY.key).removePrefix("-").toIntOrNull() ?: DEFAULT)
    }
}

/** A pen the user saved with its colour and width, to switch to with one tap. */
data class FavouritePen(
    val type: PenType,
    val colorArgb: Int,
    val width: Float,
    /** Ballpoint only. */
    val lineStyle: LineStyle = LineStyle.SOLID,
    /** Calligraphy only. */
    val nibAngle: Int = NibAngle.DEFAULT,
    val pressure: Int = type.startPressure,
) {
    val spec get() = PenSpec(type, lineStyle, pressure, nibAngle).clean()

    /** Without the settings its pen doesn't use, so two pens that draw the same are equal. */
    fun clean() = spec.let { copy(lineStyle = it.lineStyle, nibAngle = it.nibAngle, pressure = it.pressure) }

    companion object {
        /** So many fit in the bar beside colours and widths. */
        const val MAX = 6

        /** [list] with [pen] at the end; unchanged if it's there already or the list is full. */
        fun add(list: List<FavouritePen>, pen: FavouritePen): List<FavouritePen> {
            val new = pen.clean()
            return if (new in list || list.size >= MAX) list else list + new
        }

        fun toJson(list: List<FavouritePen>) = JSONArray().apply {
            list.forEach { p ->
                put(JSONObject().put("pen", p.type.name).put("color", p.colorArgb).put("width", p.width.toDouble())
                    .put("line", p.lineStyle.name).put("nib", p.nibAngle).put("pressure", p.pressure))
            }
        }

        /** Skips entries this version can't read. */
        fun fromJson(array: JSONArray?): List<FavouritePen> {
            var list = emptyList<FavouritePen>()
            for (i in 0 until (array?.length() ?: 0)) {
                val o = array!!.optJSONObject(i) ?: continue
                val type = PenType.entries.firstOrNull { it.name == o.optString("pen") } ?: continue
                if (!o.has("color")) continue
                val width = o.optDouble("width", type.kind.defaults[1].toDouble()).toFloat()
                if (!width.isFinite()) continue
                list = add(list, FavouritePen(
                    type, o.getInt("color"), width.coerceIn(type.kind.min, type.kind.max),
                    LineStyle.entries.firstOrNull { it.name == o.optString("line") } ?: LineStyle.SOLID,
                    o.optInt("nib", NibAngle.DEFAULT), o.optInt("pressure", type.startPressure),
                ))
            }
            return list
        }
    }
}
