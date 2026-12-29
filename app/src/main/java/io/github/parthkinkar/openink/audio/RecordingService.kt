package io.github.parthkinkar.openink.audio

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import io.github.parthkinkar.openink.MainActivity
import io.github.parthkinkar.openink.OpeninkApp
import io.github.parthkinkar.openink.R

/**
 * Keeps a recording going when the user leaves Openink or the screen goes off. Android requires a
 * notification for that; it shows how long it has been recording and has Stop, Pause and Bookmark buttons.
 */
class RecordingService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val recordings = (application as OpeninkApp).recordings
        if (intent?.action != null) {
            when (intent.action) {
                ACTION_STOP -> recordings.stop() // calls halt()
                ACTION_PAUSE -> recordings.pauseRecording()
                ACTION_RESUME -> recordings.resumeRecording()
                ACTION_BOOKMARK -> recordings.bookmarkLive()
            }
            if (instance == null) stopSelf()
            return START_NOT_STICKY
        }
        instance = this
        // startForeground must always happen once started, even if the recording just ended.
        runCatching {
            ServiceCompat.startForeground(this, NOTIFICATION_ID, notification(recordings.live.value), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        }.onFailure { Log.w("Recordings", "Couldn't run in the foreground", it) }
        if (recordings.live.value == null) halt()
        return START_NOT_STICKY
    }

    /** The recording was paused, resumed or bookmarked: the notification says so. */
    fun refresh() {
        val live = (application as OpeninkApp).recordings.live.value ?: return
        // Without the permission Android shows none anyway.
        runCatching { getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, notification(live)) }
    }

    fun halt() {
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        if (instance === this) instance = null
        stopSelf()
    }

    override fun onDestroy() {
        if (instance === this) instance = null
        super.onDestroy()
    }

    private fun notification(live: RecordingManager.Live?): Notification {
        val nm = getSystemService(NotificationManager::class.java)
        if (nm.getNotificationChannel(CHANNEL) == null) {
            // Not among the silent ones: there Android bundles it with the focus timer and hides Stop
            // two levels deep. It makes no sound itself (that would be on the recording).
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Audio recording", NotificationManager.IMPORTANCE_DEFAULT).apply {
                setShowBadge(false)
                setSound(null, null)
                enableVibration(false)
            })
        }
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val open = PendingIntent.getActivity(this, 7200, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), flags)
        fun action(code: Int, name: String) = PendingIntent.getService(this, code, Intent(this, RecordingService::class.java).setAction(name), flags)
        val ticking = live != null && !live.paused
        val marks = live?.bookmarks.orEmpty().size
        val title = live?.let { (application as OpeninkApp).library.state.value.notebook(it.notebookId)?.title }
        return NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_mic)
            .setContentTitle(if (live?.paused == true) "Recording paused at ${InkPlayback.clock(live.elapsed())}" else "Recording audio")
            .setContentText(listOfNotNull(title, when (marks) { 0 -> null; 1 -> "1 bookmark"; else -> "$marks bookmarks" }).joinToString(" · "))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(open)
            .setUsesChronometer(ticking).setWhen(System.currentTimeMillis() - (live?.elapsed() ?: 0)).setShowWhen(ticking)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .addAction(0, "Stop", action(7201, ACTION_STOP))
            .apply {
                if (live?.paused == true) addAction(0, "Resume", action(7202, ACTION_RESUME)) else addAction(0, "Pause", action(7203, ACTION_PAUSE))
            }
            .addAction(0, "Bookmark", action(7204, ACTION_BOOKMARK))
            .build()
    }

    companion object {
        private const val CHANNEL = "audio_recording"
        private const val NOTIFICATION_ID = 7201
        private const val ACTION_STOP = "io.github.parthkinkar.openink.RECORDING_STOP"
        private const val ACTION_PAUSE = "io.github.parthkinkar.openink.RECORDING_PAUSE"
        private const val ACTION_RESUME = "io.github.parthkinkar.openink.RECORDING_RESUME"
        private const val ACTION_BOOKMARK = "io.github.parthkinkar.openink.RECORDING_BOOKMARK"
        var instance: RecordingService? = null
            private set
    }
}
