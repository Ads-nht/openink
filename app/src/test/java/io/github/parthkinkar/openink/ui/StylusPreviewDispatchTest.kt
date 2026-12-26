package io.github.parthkinkar.openink.ui

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.junit.Assert.*
import org.junit.Test

class StylusPreviewDispatchTest {
    @Test
    fun diskWorkCanProceedWhilePreviewRenders() = runBlocking<Unit> {
        Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { disk ->
            Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { renderer ->
                val started = CompletableDeferred<Unit>()
                val release = CountDownLatch(1)
                val preview = async {
                    renderPreviewOffDisk(disk, renderer) {
                        val readThread = Thread.currentThread()
                        val render = {
                            assertNotSame(readThread, Thread.currentThread())
                            started.complete(Unit)
                            assertTrue(release.await(5, TimeUnit.SECONDS))
                            "preview"
                        }
                        render
                    }
                }
                try {
                    withTimeout(3000) { started.await() }
                    assertEquals("save", withTimeout(3000) { withContext(disk) { "save" } })
                } finally {
                    release.countDown()
                }
                assertEquals("preview", preview.await())
            }
        }
    }

    @Test
    fun cancelledHoverCannotDeliverRenderedResult() = runBlocking<Unit> {
        Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { disk ->
            Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { renderer ->
                val started = CompletableDeferred<Unit>()
                val release = CountDownLatch(1)
                var delivered = false
                val preview = launch {
                    renderPreviewOffDisk(disk, renderer) {
                        val render = {
                            started.complete(Unit)
                            assertTrue(release.await(5, TimeUnit.SECONDS))
                            "stale preview"
                        }
                        render
                    }
                    delivered = true
                }
                try {
                    withTimeout(3000) { started.await() }
                    preview.cancel()
                } finally {
                    release.countDown()
                }
                preview.cancelAndJoin()
                assertFalse(delivered)
            }
        }
    }

    @Test
    fun unavailableSnapshotDoesNotCreatePreview() = runBlocking<Unit> {
        Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { disk ->
            Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { renderer ->
                assertNull(renderPreviewOffDisk<String>(disk, renderer) { null })
            }
        }
    }
}
