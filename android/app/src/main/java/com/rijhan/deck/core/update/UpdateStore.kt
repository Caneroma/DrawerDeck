package com.rijhan.deck.core.update

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map

// Own DataStore file so the update state never touches the settings or pairing stores.
private val Context.deckUpdateDataStore: DataStore<Preferences> by
    preferencesDataStore(name = "deck_update")

private val LAST_CHECK_KEY = longPreferencesKey("last_check_ms")
private val AVAILABLE_VERSION_KEY = stringPreferencesKey("available_version")
private val AVAILABLE_NOTES_KEY = stringPreferencesKey("available_notes")
private val AVAILABLE_URL_KEY = stringPreferencesKey("available_url")

/** What was saved by the last check: when it ran, and the newer release it found, if any. */
data class UpdateSnapshot(val lastCheckMs: Long? = null, val available: LatestRelease? = null)

/** Persists the last check time and the last known newer release in DataStore Preferences. */
class UpdateStore(context: Context) {
    private val appContext = context.applicationContext

    val snapshot: Flow<UpdateSnapshot> = appContext.deckUpdateDataStore.data
        .catch { error ->
            if (error is IOException) emit(emptyPreferences()) else throw error
        }
        .map { preferences ->
            UpdateSnapshot(
                lastCheckMs = preferences[LAST_CHECK_KEY],
                available = preferences[AVAILABLE_VERSION_KEY]?.let { version ->
                    val url = preferences[AVAILABLE_URL_KEY].orEmpty()
                    val parsed = AppVersion.parse(version)
                    if (parsed == null || !url.startsWith("https://github.com/")) {
                        null
                    } else {
                        LatestRelease(parsed, preferences[AVAILABLE_NOTES_KEY].orEmpty(), url)
                    }
                },
            )
        }

    suspend fun save(snapshot: UpdateSnapshot) {
        appContext.deckUpdateDataStore.edit { preferences ->
            val lastCheck = snapshot.lastCheckMs
            if (lastCheck == null) preferences.remove(LAST_CHECK_KEY) else preferences[LAST_CHECK_KEY] = lastCheck
            val available = snapshot.available
            if (available == null) {
                preferences.remove(AVAILABLE_VERSION_KEY)
                preferences.remove(AVAILABLE_NOTES_KEY)
                preferences.remove(AVAILABLE_URL_KEY)
            } else {
                preferences[AVAILABLE_VERSION_KEY] = available.version.toString()
                preferences[AVAILABLE_NOTES_KEY] = available.notes
                preferences[AVAILABLE_URL_KEY] = available.pageUrl
            }
        }
    }
}
