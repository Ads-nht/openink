package io.github.parthkinkar.openink.ui

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.withContext

/**
 * Snapshot persisted preview data on the serial disk dispatcher, then release it before
 * executing the rendering job. withContext also prevents delivery of a result after
 * the hover coroutine has been cancelled, even if synchronous rendering already began.
 */
internal suspend fun <T> renderPreviewOffDisk(
    diskDispatcher: CoroutineDispatcher,
    renderingDispatcher: CoroutineDispatcher,
    readRenderJob: () -> (() -> T?)?,
): T? {
    val renderJob = withContext(diskDispatcher) { readRenderJob() } ?: return null
    return withContext(renderingDispatcher) { renderJob() }
}
