package com.rijhan.deck.core.pages

/**
 * Pure helpers over the app's six pages. The order and the enabled flags come from the PC
 * (see [PageLayout]). Kept free of Android imports so the rules can be exercised by JVM tests.
 */
object PageConfigOps {
    fun defaults(): List<PageConfig> = listOf(
        PageConfig(id = "usage", type = PageType.USAGE, title = "Usage"),
        PageConfig(id = "macros", type = PageType.MACROS, title = "Macros"),
        PageConfig(id = "media", type = PageType.MEDIA, title = "Media"),
        PageConfig(id = "system", type = PageType.SYSTEM, title = "System"),
        PageConfig(id = "touchpad", type = PageType.TOUCHPAD, title = "Touchpad"),
        PageConfig(id = "keyboard", type = PageType.KEYBOARD, title = "Keyboard"),
    )

    /** The page with [selectedId], or the first page when it is not in [pages]. */
    fun selectedOrDefault(pages: List<PageConfig>, selectedId: String?): PageConfig? =
        pages.firstOrNull { it.id == selectedId } ?: pages.firstOrNull()
}
