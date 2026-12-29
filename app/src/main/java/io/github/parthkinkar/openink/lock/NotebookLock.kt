package io.github.parthkinkar.openink.lock

import android.app.Activity
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.os.SystemClock
import android.util.Log
import androidx.core.content.ContextCompat

/**
 * Asks for the tablet's fingerprint, face, PIN, pattern or password before locked notebooks are
 * shown. Android does the checking; Openink only hears yes or no. This keeps people who hold the
 * unlocked tablet out. It does not encrypt the notes.
 */
class NotebookLock(context: Context) {
    private val app = context.applicationContext
    private val keyguard = app.getSystemService(KeyguardManager::class.java)

    val session = LockSession(SystemClock::elapsedRealtime)
    val unlocked get() = session.unlocked

    private var asking = false

    init {
        ContextCompat.registerReceiver(app, object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) { session.lock() }
        }, IntentFilter(Intent.ACTION_SCREEN_OFF), ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    /** The tablet has a PIN, pattern or password; without one there is nothing to ask for. */
    fun available(): Boolean = keyguard.isDeviceSecure

    /** Runs [then] once locked notebooks may be shown; not at all if the user cancels. Main thread. */
    fun unlock(activity: Activity, title: String, then: () -> Unit = {}) {
        if (unlocked.value) { then(); return }
        // Removing the tablet's screen lock takes the PIN itself, so this lets nobody in who
        // couldn't get in before, and the user isn't shut out of their own notes.
        if (!available()) { session.unlock(); then(); return }
        if (asking) return
        asking = true
        val builder = BiometricPrompt.Builder(activity).setTitle("Unlock notebooks").setSubtitle(title)
        if (Build.VERSION.SDK_INT >= 30) {
            builder.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION") builder.setDeviceCredentialAllowed(true)
        }
        try {
            builder.build().authenticate(CancellationSignal(), activity.mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) {
                    asking = false
                    session.unlock()
                    then()
                }
                override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) { asking = false }
            })
        } catch (e: RuntimeException) {
            asking = false
            Log.w("OpeninkLock", "Couldn't ask for the screen lock", e)
        }
    }
}
