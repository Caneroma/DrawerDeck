package com.rijhan.deck.ui.home

import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.SensorKind
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.ui.pages.macros.macroSections
import com.rijhan.deck.ui.pages.media.MediaScreen
import com.rijhan.deck.ui.pages.media.isPlaying
import com.rijhan.deck.ui.pages.media.mediaScreenFor
import com.rijhan.deck.ui.pages.media.mediaTitleText
import com.rijhan.deck.ui.pages.system.SystemFormat
import kotlin.math.roundToInt

/** One of the four group cards on the grouped remote home. */
enum class HomeGroupId { MONITOR, BUTTONS, MEDIA, INPUT }

/** A home card's group: fixed membership, pages in the PC layout order. */
data class HomeGroup(
    val id: HomeGroupId,
    val title: String,
    val pages: List<PageConfig>,
)

/** Which group a PC page belongs to. Membership is fixed by page type. */
fun homeGroupId(type: PageType): HomeGroupId = when (type) {
    PageType.USAGE, PageType.SYSTEM -> HomeGroupId.MONITOR
    PageType.MACROS -> HomeGroupId.BUTTONS
    PageType.MEDIA -> HomeGroupId.MEDIA
    PageType.TOUCHPAD, PageType.KEYBOARD -> HomeGroupId.INPUT
}

/** Display title of a group card and its group page. */
fun homeGroupTitle(id: HomeGroupId): String = when (id) {
    HomeGroupId.MONITOR -> "Monitor"
    HomeGroupId.BUTTONS -> "Buttons"
    HomeGroupId.MEDIA -> "Media"
    HomeGroupId.INPUT -> "Input"
}

/** Monitor and Input can hold two pages and show a segment switcher. */
fun isTwoPageGroup(id: HomeGroupId): Boolean =
    id == HomeGroupId.MONITOR || id == HomeGroupId.INPUT

/** Header title of an opened group: the group title for two-page groups, else the page title. */
fun groupHeaderTitle(group: HomeGroup, page: PageConfig): String =
    if (isTwoPageGroup(group.id)) group.title else page.title

/**
 * Builds the home groups from the resolved, enabled pages in layout order. Group order follows
 * the first page of each group in the layout; pages inside a group keep layout order; empty
 * groups are dropped.
 */
fun homeGroups(pages: List<PageConfig>): List<HomeGroup> {
    if (pages.isEmpty()) return emptyList()
    val order = pages.map { homeGroupId(it.type) }.distinct()
    return order.map { id ->
        HomeGroup(
            id = id,
            title = homeGroupTitle(id),
            pages = pages.filter { homeGroupId(it.type) == id },
        )
    }
}

/** The streams the home card previews read while it is the active destination. */
fun homeStreams(): Set<Stream> =
    setOf(Stream.STREAM_SYSTEM, Stream.STREAM_MACROS, Stream.STREAM_MEDIA)

/** Home is the card screen; a group page is one opened group with a selected page. */
sealed interface HomeDestination {
    data object Home : HomeDestination
    data class Group(val groupId: HomeGroupId, val pageId: String) : HomeDestination
}

/** Opens a group page with [pageId] selected, or its first page when none or unknown. */
fun openGroup(
    groups: List<HomeGroup>,
    groupId: HomeGroupId,
    pageId: String? = null,
): HomeDestination {
    val group = groups.firstOrNull { it.id == groupId } ?: return HomeDestination.Home
    val page = group.pages.firstOrNull { it.id == pageId }
        ?: group.pages.firstOrNull()
        ?: return HomeDestination.Home
    return HomeDestination.Group(group.id, page.id)
}

/** Switches the selected segment of an opened group. On home this is a no-op. */
fun switchSegment(destination: HomeDestination, pageId: String): HomeDestination =
    if (destination is HomeDestination.Group) destination.copy(pageId = pageId) else destination

/** Back from a group page returns home. On home this stays home. */
fun back(destination: HomeDestination): HomeDestination = HomeDestination.Home

/** Keeps a restored destination valid when the PC layout has changed meanwhile. */
fun resolveDestination(destination: HomeDestination, groups: List<HomeGroup>): HomeDestination {
    if (destination !is HomeDestination.Group) return destination
    val group = groups.firstOrNull { it.id == destination.groupId } ?: return HomeDestination.Home
    val page = group.pages.firstOrNull { it.id == destination.pageId }
        ?: group.pages.firstOrNull()
        ?: return HomeDestination.Home
    return if (page.id == destination.pageId) destination else HomeDestination.Group(group.id, page.id)
}

private const val HOME_KEY = "home"
private const val GROUP_PREFIX = "group:"

/** Saved-state string for [destination]. */
fun encodeDestination(destination: HomeDestination): String = when (destination) {
    HomeDestination.Home -> HOME_KEY
    is HomeDestination.Group -> "$GROUP_PREFIX${destination.groupId.name}:${destination.pageId}"
}

/** Restores [encodeDestination]; anything unknown reads as home. */
fun decodeDestination(value: String?): HomeDestination {
    if (value.isNullOrBlank() || value == HOME_KEY) return HomeDestination.Home
    if (!value.startsWith(GROUP_PREFIX)) return HomeDestination.Home
    val rest = value.removePrefix(GROUP_PREFIX)
    val split = rest.indexOf(':')
    if (split <= 0 || split == rest.lastIndex) return HomeDestination.Home
    val groupId = HomeGroupId.entries.firstOrNull { it.name == rest.substring(0, split) }
        ?: return HomeDestination.Home
    return HomeDestination.Group(groupId, rest.substring(split + 1))
}

// ---- Home card models ----

/** Placeholder shown by a monitor preview before the first snapshot or without a sensor. */
const val HOME_PLACEHOLDER = "--"

data class HomeMonitorCard(
    val cpuText: String,
    val cpuFraction: Float,
    val gpuText: String,
    val gpuFraction: Float,
    val fanText: String?,
)

/** Monitor preview from the latest system snapshot. Before it: dashes. */
fun homeMonitor(system: SystemSnapshot?): HomeMonitorCard {
    if (system == null) {
        return HomeMonitorCard(
            cpuText = HOME_PLACEHOLDER,
            cpuFraction = 0f,
            gpuText = HOME_PLACEHOLDER,
            gpuFraction = 0f,
            fanText = null,
        )
    }
    val cpu = if (system.cpuUsagePercent.isFinite()) {
        system.cpuUsagePercent.coerceIn(0.0, 100.0)
    } else {
        0.0
    }
    val gpu = SystemFormat.primaryGpuTemp(system.sensorsList)
    val fan = system.sensorsList.firstOrNull { it.kind == SensorKind.SENSOR_KIND_FAN_RPM }
    return HomeMonitorCard(
        cpuText = "${cpu.roundToInt()}%",
        cpuFraction = (cpu / 100.0).toFloat(),
        gpuText = gpu?.let(SystemFormat::sensorValue) ?: HOME_PLACEHOLDER,
        gpuFraction = gpu?.let { (it.value.coerceIn(0.0, 100.0) / 100.0).toFloat() } ?: 0f,
        fanText = fan?.let(SystemFormat::sensorValue),
    )
}

private const val HOME_MACRO_KEY_LIMIT = 4

data class HomeMacroCard(
    val keys: List<Macro>,
    val caption: String?,
)

/** Up to four macro keys in the Macros page section order, plus the catalog count caption. */
fun homeMacroCard(macros: MacroList?): HomeMacroCard {
    val all = macros?.macrosList.orEmpty()
    val keys = macroSections(all)
        .flatMap { section -> section.macros }
        .take(HOME_MACRO_KEY_LIMIT)
    val caption = when (all.size) {
        0 -> null
        1 -> "1 macro"
        else -> "${all.size} macros"
    }
    return HomeMacroCard(keys = keys, caption = caption)
}

data class HomeMediaCard(
    val caption: String,
    val hasTrack: Boolean,
    val playing: Boolean,
    val canPlayPause: Boolean,
    val canPrevious: Boolean,
    val canNext: Boolean,
)

/** Media preview and transport rules, matching the Media page's enabled rules. */
fun homeMediaCard(media: MediaSnapshot?, ready: Boolean): HomeMediaCard {
    val hasTrack = media != null && mediaScreenFor(media) is MediaScreen.Track
    val canControl = hasTrack && media?.canControl == true && ready
    return HomeMediaCard(
        caption = if (hasTrack) mediaTitleText(media?.title.orEmpty()) else "Nothing playing",
        hasTrack = hasTrack,
        playing = isPlaying(media),
        canPlayPause = canControl,
        canPrevious = canControl && media?.canPrevious == true,
        canNext = canControl && media?.canNext == true,
    )
}

/** One column on phones, two columns at about 600 dp and wider. */
fun homeGridColumns(widthDp: Int): Int = if (widthDp >= 600) 2 else 1
