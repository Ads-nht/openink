package io.github.parthkinkar.openink

import io.github.parthkinkar.openink.canvas.PaceQueue
import org.junit.Assert.*
import org.junit.Test

class InkPacerTest {
    @Test fun onlyAFewDrawingsAtOnce() {
        val q = PaceQueue(limit = 2, quickLimit = 2, quickMs = 16, unread = 2, staleMs = 200)
        assertTrue(q.isFree(0)); q.sent(10, 0)
        assertTrue(q.isFree(1)); q.sent(14, 1)
        assertFalse(q.isFree(2))
        val first = q.submitted(10)!!
        assertFalse("handed over isn't finished", q.isFree(3))
        q.finished(first, 4)
        assertTrue(q.isFree(4))
    }

    @Test fun oneReportCanCoverSeveralDrawings() {
        val q = PaceQueue(2, 2, 16, 9, 200)
        q.sent(10, 0); q.sent(14, 1)
        val t = q.submitted(14)!!
        assertNull("each sample reports; only the first is news", q.submitted(14))
        q.finished(t, 2)
        q.sent(18, 2); assertTrue(q.isFree(2))
    }

    @Test fun aReportOfAnOlderSampleLeavesTheNewer() {
        val q = PaceQueue(1, 1, 16, 9, 200)
        q.sent(20, 0)
        assertNull(q.submitted(12))
        assertFalse(q.isFree(1))
    }

    @Test fun aLateReportOfAForgottenDrawingChangesNothing() {
        val q = PaceQueue(1, 1, 16, 9, 200)
        q.sent(10, 0); val old = q.submitted(10)!!
        assertFalse(q.isFree(199)); assertTrue(q.isFree(200))
        q.sent(210, 200); q.finished(old, 201)
        assertFalse(q.isFree(201))
    }

    /** A pen at 240 movements a second, a chip that needs 33 ms: ink is never more than a few drawings late. */
    @Test fun aSlowChipNeverGetsALongQueue() {
        val q = PaceQueue(2, 4, 16, 9, 200)
        var chipFree = 0.0; var worst = 0.0; var later = 0.0; var held = -1L
        val done = ArrayDeque<Triple<Double, Int, Long>>()
        var t = 0.0
        fun send(sample: Long, now: Double) {
            q.sent(sample, now.toLong())
            chipFree = maxOf(chipFree, now) + 33
            done.addLast(Triple(chipFree, q.submitted(sample)!!, sample))
        }
        while (t < 8000) {
            while (done.isNotEmpty() && done.first().first <= t) {
                val (at, ticket, sample) = done.removeFirst()
                worst = maxOf(worst, at - sample); if (t > 1000) later = maxOf(later, at - sample); q.finished(ticket, at.toLong())
                if (held >= 0 && q.isFree(at.toLong())) { send(held, at); held = -1 }
            }
            if (held < 0 && q.isFree(t.toLong())) send(t.toLong(), t) else held = t.toLong()
            t += 1000.0 / 240
        }
        // The first four go out before the chip is known to be slow.
        assertTrue("worst $worst ms", worst < 140)
        assertTrue("later $later ms", later < 80)
    }

    @Test fun aQuickChipMayHaveMore_aSlowOneNot() {
        val q = PaceQueue(2, 4, 16, 9, 200)
        repeat(4) { assertTrue(q.isFree(0)); q.sent(it.toLong(), 0) }
        assertFalse(q.isFree(1))
        q.finished(q.submitted(1)!!, 40) // slow: two left, no room
        assertFalse(q.isFree(40))
        q.finished(q.submitted(3)!!, 45); assertTrue(q.isFree(45))
        q.sent(50, 50); q.finished(q.submitted(50)!!, 58) // quick again
        repeat(4) { assertTrue(q.isFree(60)); q.sent(60L + it, 60) }
    }

    @Test fun movementsNotYetReadHoldBackTheNext() {
        val q = PaceQueue(2, 4, 16, 2, 200)
        q.sent(1, 0); assertTrue(q.isFree(0)); q.sent(2, 0)
        assertFalse(q.isFree(1))
        q.submitted(1); assertTrue(q.isFree(1))
    }
}
