package com.rijhan.deck.core.pages

import com.rijhan.deck.proto.HostConfig
import com.rijhan.deck.proto.PageConfig as PcPage
import org.junit.Assert.assertEquals
import org.junit.Test

class PageLayoutTest {
    private val defaults = PageConfigOps.defaults()

    private fun layout(vararg pages: Pair<String, Boolean>, revision: Long = 1L): HostConfig {
        val builder = HostConfig.newBuilder().setRevision(revision)
        for ((id, enabled) in pages) {
            builder.addPages(PcPage.newBuilder().setId(id).setEnabled(enabled).build())
        }
        return builder.build()
    }

    private fun ids(pages: List<PageConfig>): List<String> = pages.map { it.id }

    @Test
    fun liveLayoutSetsOrderAndSkipsDisabledPages() {
        val live = layout("macros" to true, "usage" to false, "media" to true)
        assertEquals(listOf("macros", "media"), ids(PageLayout.resolve(live, null, defaults)))
    }

    @Test
    fun liveLayoutKeepsThePcOrderForEveryPage() {
        val live = layout(
            "keyboard" to true,
            "touchpad" to true,
            "system" to true,
            "media" to true,
            "macros" to true,
            "usage" to true,
        )
        assertEquals(
            listOf("keyboard", "touchpad", "system", "media", "macros", "usage"),
            ids(PageLayout.resolve(live, null, defaults)),
        )
    }

    @Test
    fun unknownIdsAreIgnored() {
        val live = layout("zapper" to true, "system" to true, "usage" to true)
        assertEquals(listOf("system", "usage"), ids(PageLayout.resolve(live, null, defaults)))
    }

    @Test
    fun emptyLiveLayoutFallsBackToDefaults() {
        val live = HostConfig.getDefaultInstance()
        assertEquals(defaults, PageLayout.resolve(live, null, defaults))
    }

    @Test
    fun duplicateIdUsesTheFirstEntryOnly() {
        val live = layout("media" to true, "usage" to true, "media" to false, "usage" to false)
        assertEquals(listOf("media", "usage"), ids(PageLayout.resolve(live, null, defaults)))

        val disabledFirst = layout("media" to false, "media" to true, "usage" to true)
        assertEquals(listOf("usage"), ids(PageLayout.resolve(disabledFirst, null, defaults)))
    }

    @Test
    fun allDisabledFallsBackToDefaults() {
        val live = layout("usage" to false, "macros" to false, "media" to false)
        assertEquals(defaults, PageLayout.resolve(live, null, defaults))
    }

    @Test
    fun onlyUnknownIdsFallBackToDefaults() {
        val live = layout("zapper" to true)
        assertEquals(defaults, PageLayout.resolve(live, null, defaults))
    }

    @Test
    fun liveLayoutWinsOverCache() {
        val cached = layout("usage" to true)
        val live = layout("system" to true)
        assertEquals(listOf("system"), ids(PageLayout.resolve(live, cached, defaults)))
    }

    @Test
    fun cachedLayoutIsUsedWhenThereIsNoLiveLayout() {
        val cached = layout("keyboard" to true, "usage" to false, "touchpad" to true)
        assertEquals(listOf("keyboard", "touchpad"), ids(PageLayout.resolve(null, cached, defaults)))
    }

    @Test
    fun emptyCacheFallsBackToDefaults() {
        assertEquals(defaults, PageLayout.resolve(null, HostConfig.getDefaultInstance(), defaults))
    }

    @Test
    fun noLayoutAtAllShowsDefaults() {
        assertEquals(defaults, PageLayout.resolve(null, null, defaults))
    }

    @Test
    fun resolvedPagesKeepTheLocalTitlesAndTypes() {
        val live = layout("media" to true)
        assertEquals(listOf(PageConfig("media", PageType.MEDIA, "Media")), PageLayout.resolve(live, null, defaults))
    }
}
