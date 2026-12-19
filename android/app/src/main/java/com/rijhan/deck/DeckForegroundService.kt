package com.rijhan.deck

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.IBinder

/**
 * Keeps the process in the foreground while a host is paired so the
 * connection survives the Activity leaving the screen. The controller itself
 * is owned by [DeckApplication]; this service only requests the foreground
 * promotion and shows the ongoing notification.
 */
class DeckForegroundService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        (application as DeckApplication).controller.start()
        DeckApplication.createConnectionChannel(application)
        startForeground(DeckApplication.NOTIFICATION_ID, buildNotification())
        return START_STICKY
    }

    private fun buildNotification(): Notification {
        val contentIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, DeckApplication.CONNECTION_CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_deck_notification)
            .setContentTitle(getString(R.string.app_name))
            .setContentText("Open Deck is keeping your PC connection ready")
            .setContentIntent(contentIntent)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_SERVICE)
            .build()
    }
}
