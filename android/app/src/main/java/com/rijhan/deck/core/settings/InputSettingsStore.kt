package com.rijhan.deck.core.settings

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.floatPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

// File-private so the DataStore name never clashes with the page layout or pairing stores.
private val Context.deckSettingsDataStore: DataStore<Preferences> by
    preferencesDataStore(name = "deck_settings")

private val POINTER_SPEED_KEY = floatPreferencesKey("pointer_speed")
// v2: the stored meaning changed when the default flipped to content-follows-fingers.
private val NATURAL_SCROLL_KEY = booleanPreferencesKey("natural_scroll_v2")
private val HAPTICS_KEY = booleanPreferencesKey("haptics")
private val KEEP_SCREEN_ON_KEY = booleanPreferencesKey("keep_screen_on")
private val THEME_ID_KEY = stringPreferencesKey("theme_id")

/** Persists the phone-side input preferences in DataStore Preferences. */
class InputSettingsStore(context: Context) {
    private val appContext = context.applicationContext

    val settings: Flow<InputSettings> = appContext.deckSettingsDataStore.data
        .catch { error ->
            if (error is IOException) {
                emit(emptyPreferences())
            } else {
                throw error
            }
        }
        .map { preferences ->
            val defaults = InputSettings()
            InputSettings(
                pointerSpeed = preferences[POINTER_SPEED_KEY] ?: defaults.pointerSpeed,
                naturalScroll = preferences[NATURAL_SCROLL_KEY] ?: defaults.naturalScroll,
                haptics = preferences[HAPTICS_KEY] ?: defaults.haptics,
                keepScreenOn = preferences[KEEP_SCREEN_ON_KEY] ?: defaults.keepScreenOn,
                themeId = preferences[THEME_ID_KEY] ?: defaults.themeId,
            ).sanitized()
        }
        .distinctUntilChanged()

    suspend fun save(settings: InputSettings) {
        val clean = settings.sanitized()
        appContext.deckSettingsDataStore.edit { preferences ->
            preferences[POINTER_SPEED_KEY] = clean.pointerSpeed
            preferences[NATURAL_SCROLL_KEY] = clean.naturalScroll
            preferences[HAPTICS_KEY] = clean.haptics
            preferences[KEEP_SCREEN_ON_KEY] = clean.keepScreenOn
            preferences[THEME_ID_KEY] = clean.themeId
        }
        // Mirrors the theme id into plain preferences so the next cold start can paint the right theme before the first frame.
        ThemeCache.write(appContext, clean.themeId)
    }
}
