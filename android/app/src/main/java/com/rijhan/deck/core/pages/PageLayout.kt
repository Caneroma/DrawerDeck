package com.rijhan.deck.core.pages

import com.rijhan.deck.proto.HostConfig

/**
 * Chooses the tabs the phone shows from the PC's page layout.
 *
 * The live [hostConfig] wins whenever it is present. Its pages are shown in the PC's order,
 * disabled pages and unknown ids are dropped. For a repeated id the first entry decides.
 * When the live layout resolves to no pages (the PC sent none, or every page is off or unknown),
 * [defaults] are shown. With no live layout, the [cached] layout from the last session is used,
 * or [defaults] when there is none.
 *
 * Pure function: no Android imports, so the rules are covered by JVM unit tests.
 */
object PageLayout {
    fun resolve(
        hostConfig: HostConfig?,
        cached: HostConfig?,
        defaults: List<PageConfig>,
    ): List<PageConfig> {
        if (hostConfig != null) {
            return fromLayout(hostConfig, defaults).ifEmpty { defaults }
        }
        if (cached != null) {
            return fromLayout(cached, defaults).ifEmpty { defaults }
        }
        return defaults
    }

    private fun fromLayout(layout: HostConfig, defaults: List<PageConfig>): List<PageConfig> {
        val byId = defaults.associateBy { it.id }
        val seen = mutableSetOf<String>()
        val result = mutableListOf<PageConfig>()
        for (entry in layout.pagesList) {
            // The first entry for an id decides, enabled or not.
            if (!seen.add(entry.id)) continue
            if (!entry.enabled) continue
            result += byId[entry.id] ?: continue
        }
        return result
    }
}
