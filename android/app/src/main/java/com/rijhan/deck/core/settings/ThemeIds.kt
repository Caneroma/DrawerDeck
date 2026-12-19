package com.rijhan.deck.core.settings

/** Theme id used when nothing is stored, and for any unknown id. */
const val DEFAULT_THEME_ID = "deck"

/** Ids of the built-in themes, in picker order. Stored in settings, so they must not change once shipped. */
val KNOWN_THEME_IDS: List<String> = listOf(
    DEFAULT_THEME_ID,
    "github-dark",
    "github-dimmed",
    "catppuccin-mocha",
    "dracula",
    "nord",
    "tokyo-night",
    "gruvbox-dark",
    "rose-pine",
    "one-dark",
)
