package com.rijhan.deck.core.pages

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive

/**
 * Pure operations on the per-phone page layout. Kept free of Android imports
 * so the rules can be exercised by JVM unit tests.
 */
object PageConfigOps {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    /** Page types that were removed from the app. Stored entries of these types are dropped on load. */
    private val REMOVED_PAGE_TYPES = setOf("MACRO_GROUP")

    fun defaults(): List<PageConfig> = listOf(
        PageConfig(id = "usage", type = PageType.USAGE, title = "Usage"),
        PageConfig(id = "macros", type = PageType.MACROS, title = "Macros"),
        PageConfig(id = "system", type = PageType.SYSTEM, title = "System"),
        PageConfig(id = "touchpad", type = PageType.TOUCHPAD, title = "Touchpad"),
        PageConfig(id = "keyboard", type = PageType.KEYBOARD, title = "Keyboard"),
    )

    fun move(pages: List<PageConfig>, id: String, delta: Int): List<PageConfig> {
        val index = pages.indexOfFirst { it.id == id }
        if (index < 0) return pages
        val target = (index + delta).coerceIn(0, pages.lastIndex)
        if (target == index) return pages
        val mutable = pages.toMutableList()
        val item = mutable.removeAt(index)
        mutable.add(target, item)
        return mutable
    }

    fun setVisible(pages: List<PageConfig>, id: String, visible: Boolean): List<PageConfig> {
        val page = pages.firstOrNull { it.id == id } ?: return pages
        if (page.visible == visible) return pages
        if (!visible && pages.count { it.visible } <= 1) return pages
        return pages.map { if (it.id == id) it.copy(visible = visible) else it }
    }

    fun visible(pages: List<PageConfig>): List<PageConfig> = pages.filter { it.visible }

    fun selectedOrDefault(pages: List<PageConfig>, selectedId: String?): PageConfig? {
        val selected = pages.firstOrNull { it.id == selectedId && it.visible }
        if (selected != null) return selected
        return pages.firstOrNull { it.visible }
    }

    fun encode(pages: List<PageConfig>): String = json.encodeToString(pages)

    /**
     * Reads the stored layout. Entries of removed page types are dropped here and
     * the order of the remaining pages is kept. The next save writes the cleaned
     * list back.
     */
    fun decode(raw: String?): List<PageConfig> {
        if (raw.isNullOrBlank()) return defaults()
        val decoded = try {
            val kept = json.parseToJsonElement(raw).jsonArray
                .filterNot(::isRemovedPageEntry)
            json.decodeFromJsonElement<List<PageConfig>>(JsonArray(kept))
        } catch (_: Exception) {
            return defaults()
        }
        return decoded.ifEmpty { defaults() }
    }

    private fun isRemovedPageEntry(element: JsonElement): Boolean {
        val type = (element as? JsonObject)?.get("type")?.jsonPrimitive?.contentOrNull
        return type in REMOVED_PAGE_TYPES
    }
}
