package com.rijhan.deck.core.pages

import java.util.UUID
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/**
 * Pure operations on the per-phone page layout. Kept free of Android imports
 * so the rules can be exercised by JVM unit tests.
 */
object PageConfigOps {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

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

    fun addMacroPage(
        pages: List<PageConfig>,
        title: String,
        group: String?,
        id: String = UUID.randomUUID().toString(),
    ): List<PageConfig> {
        val normalizedGroup = group?.trim()?.takeIf { it.isNotEmpty() }
        val normalizedTitle = title.trim().take(24).ifBlank {
            normalizedGroup?.take(24) ?: "Macros"
        }
        return pages + PageConfig(
            id = id,
            type = PageType.MACRO_GROUP,
            title = normalizedTitle,
            visible = true,
            group = normalizedGroup,
        )
    }

    fun remove(pages: List<PageConfig>, id: String): List<PageConfig> {
        val index = pages.indexOfFirst { it.id == id }
        if (index < 0) return pages
        if (pages[index].type != PageType.MACRO_GROUP) return pages
        return pages.filterNot { it.id == id }
    }

    fun visible(pages: List<PageConfig>): List<PageConfig> = pages.filter { it.visible }

    fun selectedOrDefault(pages: List<PageConfig>, selectedId: String?): PageConfig? {
        val selected = pages.firstOrNull { it.id == selectedId && it.visible }
        if (selected != null) return selected
        return pages.firstOrNull { it.visible }
    }

    fun encode(pages: List<PageConfig>): String = json.encodeToString(pages)

    fun decode(raw: String?): List<PageConfig> {
        if (raw.isNullOrBlank()) return defaults()
        val decoded = try {
            json.decodeFromString<List<PageConfig>>(raw)
        } catch (_: Exception) {
            return defaults()
        }
        return decoded.ifEmpty { defaults() }
    }
}
