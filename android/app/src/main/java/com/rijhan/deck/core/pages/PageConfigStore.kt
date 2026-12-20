package com.rijhan.deck.core.pages

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.rijhan.deck.proto.HostConfig
import java.io.IOException
import java.util.Base64
import kotlinx.coroutines.flow.first

// File-private extension so the DataStore name never clashes with the pairing store.
private val Context.deckPagesDataStore: DataStore<Preferences> by
    preferencesDataStore(name = "deck_pages")

/**
 * Stores the last page layout of each paired PC, keyed by host id, as the protobuf bytes in
 * base64. The PC is the owner of the layout; this copy only serves the tabs before a live
 * layout arrives and while offline.
 */
class PageConfigStore(context: Context) : HostLayoutCache {
    private val appContext = context.applicationContext

    override suspend fun load(hostId: String): HostConfig? {
        val preferences = try {
            appContext.deckPagesDataStore.data.first()
        } catch (_: IOException) {
            return null
        }
        return preferences[layoutKey(hostId)]?.let(::decode)
    }

    override suspend fun save(hostId: String, layout: HostConfig) {
        val encoded = Base64.getEncoder().encodeToString(layout.toByteArray())
        appContext.deckPagesDataStore.edit { preferences ->
            preferences[layoutKey(hostId)] = encoded
        }
    }

    private fun layoutKey(hostId: String) = stringPreferencesKey("pc_layout_$hostId")

    private fun decode(raw: String): HostConfig? = try {
        HostConfig.parseFrom(Base64.getDecoder().decode(raw))
    } catch (_: Exception) {
        null
    }
}
