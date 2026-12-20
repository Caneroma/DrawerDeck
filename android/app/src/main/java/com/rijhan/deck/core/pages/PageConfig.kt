package com.rijhan.deck.core.pages

import kotlinx.serialization.Serializable

/** Kind of command page shown in the phone's tab bar. */
@Serializable
enum class PageType {
    USAGE,
    MACROS,
    MEDIA,
    SYSTEM,
    TOUCHPAD,
    KEYBOARD,
}

/**
 * One tab in the phone's layout. The PC decides which pages exist and their
 * order; see [PageLayout].
 */
@Serializable
data class PageConfig(
    val id: String,
    val type: PageType,
    val title: String,
)
