package io.github.parthkinkar.openink

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.core.content.ContextCompat

/**
 * Honor's pencils: MagicOS (7 and later) tells the app in front about a double tap with a broadcast,
 * not with a pen button. (The Choice Pencil sends key 755 as well; reacting to both would switch
 * twice.) Honor's guide says to listen only while the window has the focus:
 * https://developer.honor.com/cn/docs/11013/guides/feature-doubleclick
 *
 * The system sends it, so the receiver has to be open to other apps; all it can do is switch
 * between the pen and the eraser.
 */
class HonorPencil(private val activity: Activity) {
    private var listening = false

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == DOUBLE_TAP) StylusButtons.doubleTapped()
        }
    }

    fun focusChanged(hasFocus: Boolean) {
        if (hasFocus == listening) return
        listening = hasFocus
        if (hasFocus) {
            ContextCompat.registerReceiver(activity, receiver, IntentFilter(DOUBLE_TAP), ContextCompat.RECEIVER_EXPORTED)
        } else {
            activity.unregisterReceiver(receiver)
        }
    }

    private companion object {
        const val DOUBLE_TAP = "com.hihonor.stylus.action.STYLUS_DOUBLE_CLICK"
    }
}
