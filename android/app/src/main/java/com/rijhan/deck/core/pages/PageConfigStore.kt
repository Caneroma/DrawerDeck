package com.rijhan.deck.core.pages

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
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

/** Set once the Media page migration has run, or once the user has saved a layout. */
private val MEDIA_PAGE_ADDED_KEY = booleanPreferencesKey("media_page_added")

/** Persists the per-phone page layout as a JSON list in DataStore Preferences. */
class PageConfigStore(context: Context) {
    private val appContext = context.applicationContext

    /**
     * The layout as the UI should see it. The Media page migration is applied in memory
     * here too, so the first emission already has the page and nothing flickers.
     */
    val pages: Flow<List<PageConfig>> = appContext.deckPagesDataStore.data
        .catch { error ->
            if (error is IOException) {
                emit(emptyPreferences())
            } else {
                throw error
            }
        }
        .map { preferences ->
            PageConfigOps.migrateMediaPage(
                pages = PageConfigOps.decode(preferences[PAGE_CONFIG_JSON_KEY]),
                alreadyMigrated = preferences[MEDIA_PAGE_ADDED_KEY] == true,
            ).pages
        }
        .distinctUntilChanged()

    /**
     * Writes the Media page migration once, so the stored layout and the flag are final
     * and a later hide or removal is never overridden. Safe to call on every start.
     */
    suspend fun migrateMediaPageOnce() {
        appContext.deckPagesDataStore.edit { preferences ->
            if (preferences[MEDIA_PAGE_ADDED_KEY] == true) return@edit
            val migration = PageConfigOps.migrateMediaPage(
                pages = PageConfigOps.decode(preferences[PAGE_CONFIG_JSON_KEY]),
                alreadyMigrated = false,
            )
            preferences[PAGE_CONFIG_JSON_KEY] = PageConfigOps.encode(migration.pages)
            preferences[MEDIA_PAGE_ADDED_KEY] = migration.migrated
        }
    }

    suspend fun save(pages: List<PageConfig>) {
        val encoded = PageConfigOps.encode(pages)
        appContext.deckPagesDataStore.edit { preferences ->
            preferences[PAGE_CONFIG_JSON_KEY] = encoded
            // A saved layout is the user's explicit choice, so the migration must not touch it.
            preferences[MEDIA_PAGE_ADDED_KEY] = true
        }
    }
}
