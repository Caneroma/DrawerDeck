package com.rijhan.deck.ui.home

import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.pages.PageLayout
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.proto.HardwareSensor
import com.rijhan.deck.proto.HostConfig
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.PageConfig as PcPage
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.proto.SensorKind
import com.rijhan.deck.proto.SystemSnapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeModelTest {
    private val defaults = PageConfigOps.defaults()

    private fun page(id: String, type: PageType, title: String = id.replaceFirstChar { it.uppercase() }) =
        PageConfig(id = id, type = type, title = title)

    private fun layout(vararg pages: Pair<String, Boolean>): HostConfig {
        val builder = HostConfig.newBuilder().setRevision(1L)
        for ((id, enabled) in pages) {
            builder.addPages(PcPage.newBuilder().setId(id).setEnabled(enabled).build())
        }
        return builder.build()
    }

    private fun macro(id: String, group: String = "", confirm: Boolean = false): Macro =
        Macro.newBuilder().setId(id).setLabel(id).setGroup(group).setConfirm(confirm).build()

    private fun media(
        title: String = "Song",
        available: Boolean = true,
        players: Int = 1,
        playing: Boolean = true,
        canControl: Boolean = true,
        canPrevious: Boolean = true,
        canNext: Boolean = false,
    ): MediaSnapshot {
        val builder = MediaSnapshot.newBuilder()
            .setAvailable(available)
            .setTitle(title)
            .setCanControl(canControl)
            .setCanPrevious(canPrevious)
            .setCanNext(canNext)
            .setState(
                if (playing) PlaybackState.PLAYBACK_STATE_PLAYING else PlaybackState.PLAYBACK_STATE_PAUSED,
            )
        repeat(players) { index ->
            builder.addPlayers(
                MediaPlayer.newBuilder()
                    .setId("player-$index")
                    .setName("Player $index")
                    .setState(builder.state)
                    .build(),
            )
        }
        return builder.build()
    }

    private fun sensor(label: String, kind: SensorKind, value: Double): HardwareSensor =
        HardwareSensor.newBuilder()
            .setId(label)
            .setLabel(label)
            .setGroup("CPU")
            .setKind(kind)
            .setValue(value)
            .build()

    // ---- Groups ----

    @Test
    fun groupsKeepFixedMembershipTitlesAndDefaultOrder() {
        val groups = homeGroups(defaults)
        assertEquals(
            listOf(HomeGroupId.MONITOR, HomeGroupId.BUTTONS, HomeGroupId.MEDIA, HomeGroupId.INPUT),
            groups.map { it.id },
        )
        assertEquals(listOf("Monitor", "Buttons", "Media", "Input"), groups.map { it.title })
        assertEquals(listOf("usage", "system"), groups.first { it.id == HomeGroupId.MONITOR }.pages.map { it.id })
        assertEquals(listOf("macros"), groups.first { it.id == HomeGroupId.BUTTONS }.pages.map { it.id })
        assertEquals(listOf("media"), groups.first { it.id == HomeGroupId.MEDIA }.pages.map { it.id })
        assertEquals(listOf("touchpad", "keyboard"), groups.first { it.id == HomeGroupId.INPUT }.pages.map { it.id })
    }

    @Test
    fun groupOrderFollowsTheFirstEnabledPageInTheLayout() {
        val pages = listOf(
            page("keyboard", PageType.KEYBOARD),
            page("media", PageType.MEDIA),
            page("system", PageType.SYSTEM),
            page("macros", PageType.MACROS),
        )
        val groups = homeGroups(pages)
        assertEquals(
            listOf(HomeGroupId.INPUT, HomeGroupId.MEDIA, HomeGroupId.MONITOR, HomeGroupId.BUTTONS),
            groups.map { it.id },
        )
    }

    @Test
    fun disabledPagesAreDroppedAndEmptyGroupsHidden() {
        // Only media and system enabled: monitor (one page), media. Buttons and Input disappear.
        val live = layout("macros" to false, "usage" to false, "system" to true, "media" to true)
        val resolved = PageLayout.resolve(live, null, defaults)
        val groups = homeGroups(resolved)
        assertEquals(listOf(HomeGroupId.MONITOR, HomeGroupId.MEDIA), groups.map { it.id })
        assertEquals(listOf("system"), groups.first { it.id == HomeGroupId.MONITOR }.pages.map { it.id })
    }

    @Test
    fun noPagesMeansNoGroups() {
        assertTrue(homeGroups(emptyList()).isEmpty())
    }

    @Test
    fun twoPageGroupsKeepLayoutOrder() {
        val pages = listOf(
            page("system", PageType.SYSTEM),
            page("usage", PageType.USAGE),
            page("keyboard", PageType.KEYBOARD),
            page("touchpad", PageType.TOUCHPAD),
        )
        val groups = homeGroups(pages)
        assertEquals(listOf("system", "usage"), groups.first { it.id == HomeGroupId.MONITOR }.pages.map { it.id })
        assertEquals(listOf("keyboard", "touchpad"), groups.first { it.id == HomeGroupId.INPUT }.pages.map { it.id })
    }

    @Test
    fun twoPageGroupClassificationAndTitles() {
        val groups = homeGroups(defaults)
        val monitor = groups.first { it.id == HomeGroupId.MONITOR }
        val macros = groups.first { it.id == HomeGroupId.BUTTONS }
        val media = groups.first { it.id == HomeGroupId.MEDIA }
        val input = groups.first { it.id == HomeGroupId.INPUT }
        assertTrue(isTwoPageGroup(monitor))
        assertTrue(isTwoPageGroup(input))
        assertFalse(isTwoPageGroup(macros))
        assertFalse(isTwoPageGroup(media))
        assertEquals("Monitor", groupHeaderTitle(monitor, monitor.pages.first()))
        assertEquals("Macros", groupHeaderTitle(macros, macros.pages.first()))
    }

    @Test
    fun aMonitorGroupWithOneEnabledPageUsesThePageTitleAndNoSegments() {
        val usageOnly = PageLayout.resolve(
            layout(
                "usage" to true,
                "system" to false,
                "macros" to false,
                "media" to false,
                "touchpad" to false,
                "keyboard" to false,
            ),
            null,
            defaults,
        )
        val usageGroup = homeGroups(usageOnly).single()
        assertEquals(HomeGroupId.MONITOR, usageGroup.id)
        assertEquals(listOf("usage"), usageGroup.pages.map { it.id })
        assertFalse(isTwoPageGroup(usageGroup))
        assertEquals("Usage", groupHeaderTitle(usageGroup, usageGroup.pages.first()))

        val systemOnly = PageLayout.resolve(
            layout(
                "usage" to false,
                "system" to true,
                "macros" to false,
                "media" to false,
                "touchpad" to false,
                "keyboard" to false,
            ),
            null,
            defaults,
        )
        val systemGroup = homeGroups(systemOnly).single()
        assertEquals(HomeGroupId.MONITOR, systemGroup.id)
        assertEquals(listOf("system"), systemGroup.pages.map { it.id })
        assertFalse(isTwoPageGroup(systemGroup))
        assertEquals("System", groupHeaderTitle(systemGroup, systemGroup.pages.first()))
    }

    // ---- Destination transitions ----

    @Test
    fun openingAGroupSelectsTheRequestedOrFirstPage() {
        val groups = homeGroups(defaults)
        val monitor = openGroup(groups, HomeGroupId.MONITOR)
        assertEquals(HomeDestination.Group(HomeGroupId.MONITOR, "usage"), monitor)

        val system = openGroup(groups, HomeGroupId.MONITOR, "system")
        assertEquals(HomeDestination.Group(HomeGroupId.MONITOR, "system"), system)

        val macros = openGroup(groups, HomeGroupId.BUTTONS)
        assertEquals(HomeDestination.Group(HomeGroupId.BUTTONS, "macros"), macros)

        assertEquals(HomeDestination.Group(HomeGroupId.INPUT, "touchpad"), openGroup(groups, HomeGroupId.INPUT))
        assertEquals(
            HomeDestination.Group(HomeGroupId.INPUT, "touchpad"),
            openGroup(
                listOf(HomeGroup(HomeGroupId.INPUT, "Input", listOf(page("touchpad", PageType.TOUCHPAD)))),
                HomeGroupId.INPUT,
                "unknown",
            ),
        )
    }

    @Test
    fun openingAMissingGroupStaysHome() {
        val groups = homeGroups(listOf(page("macros", PageType.MACROS)))
        assertEquals(HomeDestination.Home, openGroup(groups, HomeGroupId.MONITOR))
    }

    @Test
    fun switchingSegmentReplacesTheSelectedPageOnlyInsideAGroup() {
        val group = HomeDestination.Group(HomeGroupId.MONITOR, "usage")
        assertEquals(
            HomeDestination.Group(HomeGroupId.MONITOR, "system"),
            switchSegment(group, "system"),
        )
        assertEquals(HomeDestination.Home, switchSegment(HomeDestination.Home, "system"))
    }

    @Test
    fun backReturnsToHome() {
        assertEquals(HomeDestination.Home, back(HomeDestination.Group(HomeGroupId.MEDIA, "media")))
        assertEquals(HomeDestination.Home, back(HomeDestination.Home))
    }

    @Test
    fun encodedDestinationsRoundTripAndBadValuesReturnHome() {
        val destinations = listOf(
            HomeDestination.Home,
            HomeDestination.Group(HomeGroupId.MONITOR, "system"),
            HomeDestination.Group(HomeGroupId.INPUT, "keyboard"),
        )
        destinations.forEach { destination ->
            assertEquals(destination, decodeDestination(encodeDestination(destination)))
        }
        assertEquals(HomeDestination.Home, decodeDestination(null))
        assertEquals(HomeDestination.Home, decodeDestination(""))
        assertEquals(HomeDestination.Home, decodeDestination("group:NOPE:usage"))
        assertEquals(HomeDestination.Home, decodeDestination("garbage"))
    }

    @Test
    fun staleDestinationsResolveAgainstTheCurrentGroups() {
        val groups = homeGroups(listOf(page("usage", PageType.USAGE), page("macros", PageType.MACROS)))
        assertEquals(
            HomeDestination.Group(HomeGroupId.MONITOR, "usage"),
            resolveDestination(HomeDestination.Group(HomeGroupId.MONITOR, "system"), groups),
        )
        assertEquals(HomeDestination.Home, resolveDestination(HomeDestination.Group(HomeGroupId.MEDIA, "media"), groups))
        assertEquals(HomeDestination.Home, resolveDestination(HomeDestination.Home, groups))
    }

    // ---- Home card models ----

    @Test
    fun macroKeysAreTheFirstFourInSectionOrderWithACaption() {
        val list = MacroList.newBuilder()
            .addMacros(macro("dev-a", group = "Dev"))
            .addMacros(macro("free-a"))
            .addMacros(macro("media-a", group = "Media"))
            .addMacros(macro("free-b"))
            .addMacros(macro("dev-b", group = "Dev"))
            .build()
        val card = homeMacroCard(list)
        assertEquals(listOf("free-a", "free-b", "dev-a", "dev-b"), card.keys.map { it.id })
        assertEquals("5 macros", card.caption)
    }

    @Test
    fun macroCardHidesTheCaptionAtZeroAndHandlesNoCatalog() {
        assertNull(homeMacroCard(null).caption)
        assertTrue(homeMacroCard(null).keys.isEmpty())
        val empty = MacroList.newBuilder().build()
        assertNull(homeMacroCard(empty).caption)
        assertTrue(homeMacroCard(empty).keys.isEmpty())
        val one = MacroList.newBuilder().addMacros(macro("only")).build()
        assertEquals("1 macro", homeMacroCard(one).caption)
        assertEquals(1, homeMacroCard(one).keys.size)
    }

    @Test
    fun mediaCardShowsTheTrackTitleAndTransportRules() {
        val ready = homeMediaCard(media(title = "Blue Moon"), ready = true)
        assertEquals("Blue Moon", ready.caption)
        assertTrue(ready.playing)
        assertTrue(ready.canPlayPause)
        assertTrue(ready.canPrevious)
        assertFalse(ready.canNext)
        assertTrue(ready.hasTrack)
    }

    @Test
    fun mediaCardBeforeASnapshotAndWhenNothingPlaysShowsNothingPlaying() {
        val none = homeMediaCard(null, ready = true)
        assertEquals("Nothing playing", none.caption)
        assertFalse(none.playing)
        assertFalse(none.canPlayPause)
        assertFalse(none.canPrevious)
        assertFalse(none.canNext)
        assertFalse(none.hasTrack)

        val stopped = homeMediaCard(media(players = 0), ready = true)
        assertEquals("Nothing playing", stopped.caption)
        assertFalse(stopped.canPlayPause)
        assertFalse(stopped.hasTrack)

        val unavailable = homeMediaCard(media(available = false), ready = true)
        assertEquals("Nothing playing", unavailable.caption)
        assertFalse(unavailable.canPlayPause)
    }

    @Test
    fun mediaCardDisablesControlsUntilReady() {
        val disconnected = homeMediaCard(media(), ready = false)
        assertFalse(disconnected.canPlayPause)
        assertFalse(disconnected.canPrevious)
        assertFalse(disconnected.canNext)
    }

    @Test
    fun monitorCardUsesPlaceholdersBeforeTheFirstSnapshot() {
        val card = homeMonitor(null)
        assertEquals("--", card.cpuText)
        assertEquals("--", card.gpuText)
        assertEquals(0f, card.cpuFraction)
        assertEquals(0f, card.gpuFraction)
        assertNull(card.fanText)
    }

    @Test
    fun monitorCardFormatsCpuGpuAndFan() {
        val snapshot = SystemSnapshot.newBuilder()
            .setCpuUsagePercent(42.4)
            .addSensors(sensor("GPU Core", SensorKind.SENSOR_KIND_TEMPERATURE_C, 61.0))
            .addSensors(sensor("CPU Fan", SensorKind.SENSOR_KIND_FAN_RPM, 1200.0))
            .build()
        val card = homeMonitor(snapshot)
        assertEquals("42%", card.cpuText)
        assertEquals(0.424f, card.cpuFraction, 0.0001f)
        assertEquals("61.0 °C", card.gpuText)
        assertEquals(0.61f, card.gpuFraction, 0.0001f)
        assertEquals("1200 RPM", card.fanText)
    }

    @Test
    fun monitorCardShowsADashWithoutAGpuSensorOrFan() {
        val snapshot = SystemSnapshot.newBuilder().setCpuUsagePercent(5.0).build()
        val card = homeMonitor(snapshot)
        assertEquals("5%", card.cpuText)
        assertEquals("--", card.gpuText)
        assertEquals(0f, card.gpuFraction)
        assertNull(card.fanText)
    }

    @Test
    fun homeGridUsesTwoColumnsFromSixHundredDp() {
        assertEquals(1, homeGridColumns(360))
        assertEquals(1, homeGridColumns(599))
        assertEquals(2, homeGridColumns(600))
        assertEquals(2, homeGridColumns(1280))
    }
}
