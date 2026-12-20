package com.rijhan.deck

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.os.Build
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.crypto.AndroidDeviceSigner
import com.rijhan.deck.core.net.DeckConnection
import com.rijhan.deck.core.net.NsdHostLocator
import com.rijhan.deck.core.pages.PageConfigStore
import com.rijhan.deck.core.settings.InputSettingsStore
import com.rijhan.deck.core.update.AppVersion
import com.rijhan.deck.core.update.OkHttpReleaseHttp
import com.rijhan.deck.core.update.UpdateRepository
import com.rijhan.deck.core.update.UpdateStore
import com.rijhan.deck.core.storage.DataStorePairedHostStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * Process-wide owner of the connection controller and its background scope.
 * The scope intentionally lives for the whole process so a paired connection
 * keeps running independently of any Activity or foreground service instance.
 */
class DeckApplication : Application() {
    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    val controller: DeckController by lazy {
        DeckController(
            transport = DeckConnection(AndroidDeviceSigner(this), appScope),
            store = DataStorePairedHostStore(this),
            locator = NsdHostLocator(this),
            scope = appScope,
            deviceName = deviceName(),
            layoutCache = pageStore,
        )
    }

    val pageStore: PageConfigStore by lazy { PageConfigStore(this) }

    val settingsStore: InputSettingsStore by lazy { InputSettingsStore(this) }

    val updateRepository: UpdateRepository by lazy {
        UpdateRepository(
            store = UpdateStore(this),
            http = OkHttpReleaseHttp(),
            repo = BuildConfig.UPDATE_REPO,
            current = AppVersion.parse(BuildConfig.VERSION_NAME),
            scope = appScope,
        )
    }

    override fun onCreate() {
        super.onCreate()
        createConnectionChannel(this)
        controller.start()
        // At most one automatic check per day, and never a visible error for it.
        appScope.launch { updateRepository.autoCheckIfDue() }
    }

    private fun deviceName(): String {
        val raw = "${Build.MANUFACTURER} ${Build.MODEL}".trim()
        return raw.ifBlank { "Android phone" }.take(64)
    }

    companion object {
        const val CONNECTION_CHANNEL_ID = "deck_connection"
        const val NOTIFICATION_ID = 1001

        fun createConnectionChannel(application: Application) {
            val manager = application.getSystemService(NotificationManager::class.java) ?: return
            if (manager.getNotificationChannel(CONNECTION_CHANNEL_ID) != null) return
            val channel = NotificationChannel(
                CONNECTION_CHANNEL_ID,
                "Connection",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Keeps the pairing to your PC ready while Open Deck is paired."
                setShowBadge(false)
                enableLights(false)
                enableVibration(false)
                setSound(null, null)
            }
            manager.createNotificationChannel(channel)
        }
    }
}
