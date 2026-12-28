package io.github.parthkinkar.openink.help

import java.text.Normalizer

/** Finds features by everyday words. Offline, forgiving about typos, endings and half-typed words. */
object FeatureSearch {
    /** What was found. [closest] is filled only when nothing fits: features that fit in part. */
    class Result(val found: List<Feature>, val closest: List<Feature>)

    /** Words that say nothing about what is being looked for. */
    private val Filler = setOf(
        "a", "an", "the", "to", "in", "on", "of", "for", "with", "and", "or", "my", "me", "i", "is", "it", "do", "does", "how",
        "can", "you", "be", "want", "need", "please", "there", "where", "what", "app", "openink", "use", "using", "tool", "feature",
    )

    private class Entry(val feature: Feature) {
        val title = words(feature.title)
        val phrases = feature.words.split(',').map(::words)
        val called = phrases.flatten()
        val how = words(feature.how)
    }

    private val entries = Features.all.map(::Entry)

    internal fun words(text: String): List<String> =
        Normalizer.normalize(text.lowercase(), Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "")
            .split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }.map(::stem)

    /** "tables" and "table", "colour" and "color" are the same word. */
    private fun stem(word: String): String {
        val w = word.replace("colour", "color").replace("favourite", "favorite")
        return if (w.length > 3 && w.endsWith("s") && !w.endsWith("ss")) w.dropLast(1) else w
    }

    /** 0 = another word, 1 = a typo away, 2 = its beginning, 3 = the word itself. */
    private fun fit(typed: String, word: String): Int = when {
        typed == word -> 3
        typed.length >= 2 && word.startsWith(typed) -> 2
        // In a short word another letter is mostly another word ("tape", "type"); a missing or swapped one is a slip.
        typed.length >= 4 && word.length >= 4 && typed[0] == word[0] && typos(typed, word) <= (if (typed.length >= 8) 2 else 1) &&
            (typed.length > 4 || word.length != 4 || typed.toList().sorted() == word.toList().sorted()) -> 1
        else -> 0
    }

    private fun best(typed: String, words: List<String>) = words.maxOfOrNull { fit(typed, it) } ?: 0

    /** Every word in the list: one that is known isn't a slip for another ("share" isn't "shape"). */
    private val known = entries.flatMap { it.title + it.called }.toSet()
    private fun isKnown(typed: String) = typed in known || known.any { typed.length >= 3 && it.startsWith(typed) }

    /**
     * Features for [query], best first. [strict] (the library's row, which must not get in the way of
     * someone searching their notes) leaves out words only found in the explanation.
     */
    fun find(query: String, strict: Boolean = false): Result {
        val all = words(query)
        val typed = all.filterNot { it in Filler }.ifEmpty { all }
        if (typed.isEmpty() || typed.sumOf { it.length } < if (strict) 3 else 2) return Result(emptyList(), emptyList())
        val exact = typed.filter(::isKnown).toSet()
        val full = ArrayList<Pair<Feature, Int>>()
        val part = ArrayList<Pair<Feature, Int>>()
        for (e in entries) {
            var score = 0
            var named = 0
            var hits = 0
            for (w in typed) {
                val least = if (w in exact) 2 else 1
                val title = best(w, e.title).takeIf { it >= least } ?: 0
                val called = best(w, e.called).takeIf { it >= least } ?: 0
                val how = if (strict) 0 else best(w, e.how).takeIf { it >= 2 } ?: 0
                val s = maxOf(title * 10, called * 8, how * 2)
                if (s > 0) hits++
                if (title > 0 || called > 0) named++
                score += s
            }
            if (hits == 0) continue
            // All of it in one name ("black paper") beats the same words found here and there.
            if (typed.size > 1 && (e.phrases + listOf(e.title)).any { p -> typed.all { best(it, p) >= 2 } }) score += 15
            if (e.title == typed || e.title == all) score += 20
            if (hits == typed.size) full += e.feature to score else if (named > 0) part += e.feature to score
        }
        fun ranked(list: List<Pair<Feature, Int>>) = list.sortedByDescending { it.second }.map { it.first }
        return Result(ranked(full), if (full.isEmpty()) ranked(part).take(5) else emptyList())
    }

    /** How many letters are wrong, missing, extra or swapped with their neighbour. */
    internal fun typos(a: String, b: String): Int {
        if (kotlin.math.abs(a.length - b.length) > 2) return 3
        val d = Array(a.length + 1) { IntArray(b.length + 1) }
        for (i in 0..a.length) d[i][0] = i
        for (j in 0..b.length) d[0][j] = j
        for (i in 1..a.length) for (j in 1..b.length) {
            val change = if (a[i - 1] == b[j - 1]) 0 else 1
            d[i][j] = minOf(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + change)
            if (i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1]) d[i][j] = minOf(d[i][j], d[i - 2][j - 2] + 1)
        }
        return d[a.length][b.length]
    }
}
