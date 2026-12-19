package com.rijhan.deck.core.pages

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

// File-private extension so the DataStore name never clashes with the pairing store.
private val Context.deckPagesDataStore: DataStore<Preferences> by
    preferencesDataStore(name = "deck_pages")

private val PAGE_CONFIG_JSON_KEY = stringPreferencesKey("page_config_json")

/** Persists the per-phone page layout as a JSON list in DataStore Preferences. */
class PageConfigStore(context: Context) {
    private val appContext = context.applicationContext

    val pages: Flow<List<PageConfig>> = appContext.deckPagesDataStore.data
        .catch { error ->
            if (error is IOException) {
                emit(emptyPreferences())
            } else {
                throw error
            }
        }
        .map { preferences ->
            PageConfigOps.decode(preferences[PAGE_CONFIG_JSON_KEY])
        }
        .distinctUntilChanged()

    suspend fun save(pages: List<PageConfig>) {
        val encoded = PageConfigOps.encode(pages)
        appContext.deckPagesDataStore.edit { preferences ->
            preferences[PAGE_CONFIG_JSON_KEY] = encoded
        }
    }
}
