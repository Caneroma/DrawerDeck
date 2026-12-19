package com.rijhan.deck.core.pages

import kotlinx.serialization.Serializable

/** Kind of command page shown in the phone's tab bar. */
@Serializable
enum class PageType {
    USAGE,
    MACROS,
    SYSTEM,
    TOUCHPAD,
    KEYBOARD,
    MACRO_GROUP,
}

/**
 * One tab in the phone's layout. Layout is local to this phone and persisted
 * as JSON in DataStore.
 */
@Serializable
data class PageConfig(
    val id: String,
    val type: PageType,
    val title: String,
    val visible: Boolean = true,
    val group: String? = null,
)
