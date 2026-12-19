package com.rijhan.deck.core.storage

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.rijhan.deck.core.net.PairedHost
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/** Persists at most one paired host across app restarts. */
interface PairedHostStore {
    val host: Flow<PairedHost?>
    suspend fun save(host: PairedHost)
    suspend fun clear()
}

// File-private extension so the store's DataStore name never clashes with
// other preferences stores (for example the page configuration store).
private val Context.deckPairingDataStore: DataStore<Preferences> by
    preferencesDataStore(name = "deck_pairing")

private val PAIRED_HOST_KEY = stringPreferencesKey("paired_host_json")

private val pairedHostJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
}

/**
 * DataStore Preferences implementation. Corrupt or outdated JSON is reported
 * as `null` (unpaired) and overwritten on the next [save].
 */
class DataStorePairedHostStore(context: Context) : PairedHostStore {
    private val appContext = context.applicationContext

    override val host: Flow<PairedHost?> = appContext.deckPairingDataStore.data
        .catch { error ->
            if (error is IOException) {
                emit(emptyPreferences())
            } else {
                throw error
            }
        }
        .map { preferences ->
            val raw = preferences[PAIRED_HOST_KEY] ?: return@map null
            try {
                pairedHostJson.decodeFromString<PairedHost>(raw)
            } catch (_: Exception) {
                null
            }
        }

    override suspend fun save(host: PairedHost) {
        val encoded = pairedHostJson.encodeToString(host)
        appContext.deckPairingDataStore.edit { preferences ->
            preferences[PAIRED_HOST_KEY] = encoded
        }
    }

    override suspend fun clear() {
        appContext.deckPairingDataStore.edit { preferences ->
            preferences.remove(PAIRED_HOST_KEY)
        }
    }
}
