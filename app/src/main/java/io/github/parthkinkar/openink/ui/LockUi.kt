package io.github.parthkinkar.openink.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.withResumed
import io.github.parthkinkar.openink.OpeninkApp
import io.github.parthkinkar.openink.model.NotebookMeta

internal tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/** Whether a notebook's contents must stay out of thumbnails and previews (also while it's unlocked). */
@Composable
internal fun lockedInLibrary(notebook: NotebookMeta): Boolean =
    (LocalContext.current.applicationContext as OpeninkApp).library.state.value.isLocked(notebook.id)

/** Shown instead of a locked notebook. Asks at once; the button asks again after a cancel. */
@Composable
internal fun LockedScreen(title: String, onBack: () -> Unit, onCloseBeside: (() -> Unit)?) {
    val c = Oi.colors
    val context = LocalContext.current
    val app = context.applicationContext as OpeninkApp
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    fun ask() { context.activity()?.let { app.lock.unlock(it, title) } }
    LaunchedEffect(Unit) { lifecycle.withResumed { ask() } }
    BackHandler(onBack = onBack)
    Box(Modifier.fillMaxSize().background(c.bg), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 420.dp).padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Box(Modifier.size(72.dp).clip(CircleShape).background(c.primarySoft), contentAlignment = Alignment.Center) {
                SymIcon(Sym.Lock, size = 34.dp, tint = c.onPrimarySoft)
            }
            Text(title.ifBlank { "Untitled" }, style = OiType.DialogTitle, color = c.text, textAlign = TextAlign.Center)
            Text("This notebook is locked. Use your fingerprint or the tablet's screen lock to open it.", style = OiType.Body, color = c.textMuted, textAlign = TextAlign.Center)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (onCloseBeside != null) OiButton("Close side by side", onCloseBeside, kind = OiButtonKind.Text)
                else OiButton("Back to library", onBack, kind = OiButtonKind.Text)
                OiButton("Unlock", ::ask, sym = Sym.LockOpen)
            }
        }
    }
}

/** Keeps the screen out of screenshots, screen recordings and the recent apps list. */
@Composable
internal fun SecureScreen() {
    val window = LocalContext.current.activity()?.window
    DisposableEffect(window) {
        window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        onDispose { window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
    }
}

/** Library → ⋮ → Lock: what the lock does, and what it doesn't. */
@Composable
internal fun LockDialog(notebook: NotebookMeta, onLock: () -> Unit, onDismiss: () -> Unit) {
    val c = Oi.colors
    val app = LocalContext.current.applicationContext as OpeninkApp
    val available = app.lock.available()
    OiDialog(onDismiss, width = 460.dp) {
        Text(if (available) "Lock “${notebook.title}”?" else "Set up a screen lock first", style = OiType.DialogTitle, color = c.text)
        if (available) {
            DlgText("Opening, exporting or deleting it will need your fingerprint or the tablet's screen lock. Its pages stay out of thumbnails, previews, library search and the graph. It locks again when you leave Openink.")
            DlgText("The lock doesn't encrypt anything. Copies in Google Drive, a notes folder, Android's backup or files you exported can still be read there. Its title, its tasks in the to-do list, and parts you copied or linked elsewhere stay visible. The lock is for this tablet only.")
            app.originals.links.value[notebook.id]?.let { DlgText("What you write here is also saved into “${it.name}”. Anyone who can open that file can read it.") }
        } else {
            DlgText("Locked notebooks open with your fingerprint or the tablet's PIN, pattern or password. Add one in Android's Settings, then come back.")
        }
        OiDialogActions {
            OiButton(if (available) "Cancel" else "Close", onDismiss, kind = OiButtonKind.Text)
            if (available) OiButton("Lock", onLock, sym = Sym.Lock)
        }
    }
}
