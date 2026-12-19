package com.rijhan.deck.core.settings

import android.content.Context
import com.rijhan.deck.ui.theme.DEFAULT_THEME_ID
import com.rijhan.deck.ui.theme.DeckPalettes

/**
 * Synchronous copy of the saved theme id. DataStore is asynchronous, so the
 * activity reads this before its first frame to avoid a flash of the default theme.
 */
object ThemeCache {
    private const val PREFS_NAME = "deck_theme_cache"
    private const val KEY_THEME_ID = "theme_id"

    fun read(context: Context): String {
        val stored = prefs(context).getString(KEY_THEME_ID, null) ?: return DEFAULT_THEME_ID
        return if (DeckPalettes.isKnownId(stored)) stored else DEFAULT_THEME_ID
    }

    fun write(context: Context, themeId: String) {
        prefs(context).edit().putString(KEY_THEME_ID, themeId).apply()
    }

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
}
