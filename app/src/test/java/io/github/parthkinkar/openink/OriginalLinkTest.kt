package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.original.OriginalLink
import io.github.parthkinkar.openink.original.Problem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OriginalLinkTest {
    private val link = OriginalLink("n1", "content://x/1", "Lecture 3.pdf", "a.pdf", 1234, "abc", "9:8", stamp = 50)

    @Test fun onlyWhatIsNewIsSaved() {
        assertFalse(link.due(50))
        assertTrue(link.due(51))
        assertTrue(link.due(49)) // Drive sync brought an older date
        assertTrue(link.copy(writing = true).due(50)) // stopped in the middle of writing
        assertTrue(link.copy(problem = Problem.FAILED).due(51))
    }

    @Test fun neverWithoutAskingOverAnotherAppsChanges() {
        assertFalse(link.copy(problem = Problem.CHANGED).due(51))
        assertFalse(link.copy(problem = Problem.NO_ACCESS, writing = true).due(51))
    }

    @Test fun keptAcrossRestarts() {
        val other = link.copy(notebookId = "n2", writing = true, savedAt = 7, problem = Problem.CHANGED)
        val text = OriginalLink.toJson(listOf(link, other))
        assertEquals(mapOf("n1" to link, "n2" to other), OriginalLink.parseAll(text))
        // A damaged entry doesn't take the others along.
        assertEquals(setOf("n2"), OriginalLink.parseAll(text.replaceFirst("\"asset\"", "\"gone\"")).keys)
    }
}
