package com.rijhan.deck.ui.pages.usage

import com.rijhan.deck.proto.ProviderUsage
import com.rijhan.deck.proto.UsageGroup
import com.rijhan.deck.proto.UsageState
import com.rijhan.deck.proto.UsageWindow
import com.rijhan.deck.proto.WindowStatus
import org.junit.Assert.assertEquals
import org.junit.Test

class UsageFormatTest {
    @Test
    fun resetCountdownHandlesUnknownAndPastTimes() {
        val now = 1_700_000_000_000L
        assertEquals("Reset time unknown", UsageFormat.resetCountdown(0, now))
        assertEquals("Reset time unknown", UsageFormat.resetCountdown(-1, now))
        assertEquals("Resetting now", UsageFormat.resetCountdown(now, now))
        assertEquals("Resetting now", UsageFormat.resetCountdown(now - 1, now))
        assertEquals("Resetting now", UsageFormat.resetCountdown(now - 10_000, now))
    }

    @Test
    fun resetCountdownUsesCeilingSeconds() {
        val now = 1_700_000_000_000L
        assertEquals("Resets in 1s", UsageFormat.resetCountdown(now + 1, now))
        assertEquals("Resets in 1s", UsageFormat.resetCountdown(now + 999, now))
        assertEquals("Resets in 1s", UsageFormat.resetCountdown(now + 1_000, now))
        assertEquals("Resets in 2s", UsageFormat.resetCountdown(now + 1_001, now))
        assertEquals("Resets in 46s", UsageFormat.resetCountdown(now + 45_900, now))
        assertEquals("Resets in 59s", UsageFormat.resetCountdown(now + 59_000, now))
        assertEquals("Resets in 60s", UsageFormat.resetCountdown(now + 59_001, now))
    }

    @Test
    fun resetCountdownFormatsMinutesHoursDaysAndOmitsZeroUnits() {
        val now = 1_700_000_000_000L
        assertEquals("Resets in 1m", UsageFormat.resetCountdown(now + 60_000, now))
        assertEquals("Resets in 59m", UsageFormat.resetCountdown(now + 3_599_999, now))
        assertEquals("Resets in 1h", UsageFormat.resetCountdown(now + 3_600_000, now))
        assertEquals("Resets in 2h 14m", UsageFormat.resetCountdown(now + 2 * 3_600_000 + 14 * 60_000, now))
        assertEquals("Resets in 1h 1m", UsageFormat.resetCountdown(now + 3_600_000 + 60_000, now))
        assertEquals("Resets in 1d", UsageFormat.resetCountdown(now + 86_400_000, now))
        assertEquals("Resets in 3d", UsageFormat.resetCountdown(now + 3 * 86_400_000 + 30 * 60_000, now))
        assertEquals("Resets in 3d 4h", UsageFormat.resetCountdown(now + 3 * 86_400_000 + 4 * 3_600_000, now))
        assertEquals("Resets in 2d 23h", UsageFormat.resetCountdown(now + 2 * 86_400_000 + 23 * 3_600_000 + 59 * 60_000, now))
    }

    @Test
    fun usedLabelClampsAndTrimsTrailingZero() {
        assertEquals("0% used", UsageFormat.usedLabel(0.0))
        assertEquals("0% used", UsageFormat.usedLabel(-12.5))
        assertEquals("42% used", UsageFormat.usedLabel(42.0))
        assertEquals("12.5% used", UsageFormat.usedLabel(12.5))
        assertEquals("33.3% used", UsageFormat.usedLabel(33.333))
        assertEquals("100% used", UsageFormat.usedLabel(100.0))
        assertEquals("100% used", UsageFormat.usedLabel(140.0))
        assertEquals("0% used", UsageFormat.usedLabel(Double.NaN))
    }

    @Test
    fun statusLabelMapsEveryState() {
        assertEquals("Live", UsageFormat.statusLabel(UsageState.USAGE_STATE_OK))
        assertEquals("Out of date", UsageFormat.statusLabel(UsageState.USAGE_STATE_STALE))
        assertEquals("Sign in needed", UsageFormat.statusLabel(UsageState.USAGE_STATE_AUTH_REQUIRED))
        assertEquals("Unavailable", UsageFormat.statusLabel(UsageState.USAGE_STATE_UNAVAILABLE))
        assertEquals("Error", UsageFormat.statusLabel(UsageState.USAGE_STATE_ERROR))
        assertEquals("Waiting", UsageFormat.statusLabel(UsageState.USAGE_STATE_UNSPECIFIED))
        assertEquals("Waiting", UsageFormat.statusLabel(UsageState.UNRECOGNIZED))
    }

    @Test
    fun durationShortFormatsLargestWholeUnit() {
        assertEquals("0s", UsageFormat.durationShort(0))
        assertEquals("0s", UsageFormat.durationShort(-500))
        assertEquals("0s", UsageFormat.durationShort(999))
        assertEquals("1s", UsageFormat.durationShort(1_000))
        assertEquals("59s", UsageFormat.durationShort(59_999))
        assertEquals("1m", UsageFormat.durationShort(60_000))
        assertEquals("59m", UsageFormat.durationShort(3_599_999))
        assertEquals("1h", UsageFormat.durationShort(3_600_000))
        assertEquals("2h", UsageFormat.durationShort(7_200_000))
    }

    @Test
    fun countdownFormatsSecondsMinutesAndHours() {
        assertEquals("0s", UsageFormat.countdown(0))
        assertEquals("0s", UsageFormat.countdown(-5))
        assertEquals("42s", UsageFormat.countdown(42))
        assertEquals("1m 00s", UsageFormat.countdown(60))
        assertEquals("1m 05s", UsageFormat.countdown(65))
        assertEquals("4m 12s", UsageFormat.countdown(252))
        assertEquals("1h 00m", UsageFormat.countdown(3_600))
        assertEquals("1h 05m", UsageFormat.countdown(3_900))
    }

    @Test
    fun refreshDescriptionSaysWhenALockedButtonIsAvailable() {
        assertEquals("Refresh", UsageFormat.refreshDescription(0))
        assertEquals("Refresh", UsageFormat.refreshDescription(-3))
        assertEquals("Refresh, available in 42s", UsageFormat.refreshDescription(42))
        assertEquals("Refresh, available in 1m 05s", UsageFormat.refreshDescription(65))
        assertEquals("Check again", UsageFormat.refreshDescription(0, action = "Check again"))
        assertEquals("Check again, available in 9s", UsageFormat.refreshDescription(9, action = "Check again"))
        assertEquals("Refresh, available in 1m 00s", UsageFormat.refreshDescription(60, action = "Refresh"))
    }

    @Test
    fun providerRowIsCompactOnlyForMissingProvidersWithoutWindows() {
        assertEquals(
            UsageFormat.ProviderRow.NOT_AVAILABLE,
            UsageFormat.providerRow(provider("a", UsageState.USAGE_STATE_AUTH_REQUIRED)),
        )
        assertEquals(
            UsageFormat.ProviderRow.NOT_AVAILABLE,
            UsageFormat.providerRow(provider("b", UsageState.USAGE_STATE_UNAVAILABLE, groups = listOf(emptyGroup()))),
        )
        assertEquals(
            UsageFormat.ProviderRow.FULL_CARD,
            UsageFormat.providerRow(provider("c", UsageState.USAGE_STATE_AUTH_REQUIRED, groups = listOf(windowGroup()))),
        )
        assertEquals(
            UsageFormat.ProviderRow.FULL_CARD,
            UsageFormat.providerRow(provider("d", UsageState.USAGE_STATE_STALE, groups = listOf(windowGroup()))),
        )
        assertEquals(
            UsageFormat.ProviderRow.FULL_CARD,
            UsageFormat.providerRow(provider("e", UsageState.USAGE_STATE_ERROR)),
        )
        assertEquals(
            UsageFormat.ProviderRow.FULL_CARD,
            UsageFormat.providerRow(provider("f", UsageState.USAGE_STATE_OK)),
        )
    }

    @Test
    fun sortProvidersKeepsHostOrderAndMovesNotAvailableLast() {
        val providers = listOf(
            provider("a", UsageState.USAGE_STATE_AUTH_REQUIRED),
            provider("b", UsageState.USAGE_STATE_OK, groups = listOf(windowGroup())),
            provider("c", UsageState.USAGE_STATE_UNAVAILABLE),
            provider("d", UsageState.USAGE_STATE_STALE, groups = listOf(windowGroup())),
        )
        assertEquals(
            listOf("b", "d", "a", "c"),
            UsageFormat.sortProviders(providers).map { it.id },
        )
    }

    @Test
    fun refreshTargetsSkipProvidersThatAreNotAvailable() {
        val providers = listOf(
            provider("claude", UsageState.USAGE_STATE_OK, groups = listOf(windowGroup())),
            provider("opencode", UsageState.USAGE_STATE_AUTH_REQUIRED),
            provider("", UsageState.USAGE_STATE_ERROR),
            provider("antigravity", UsageState.USAGE_STATE_ERROR),
        )
        assertEquals(listOf("claude", "antigravity"), UsageFormat.refreshTargets(providers))
    }

    @Test
    fun groupLabelIsHiddenWhenItRepeatsTheProviderName() {
        assertEquals(null, UsageFormat.groupLabelFor(groupLabel = "Claude", providerName = "Claude"))
        assertEquals(null, UsageFormat.groupLabelFor(groupLabel = "CLAUDE", providerName = "Claude"))
        assertEquals(null, UsageFormat.groupLabelFor(groupLabel = "opencode go", providerName = "OpenCode Go"))
        assertEquals(null, UsageFormat.groupLabelFor(groupLabel = "  OpenCode Go ", providerName = "OpenCode Go"))
    }

    @Test
    fun groupLabelIsShownInUppercaseWhenItAddsInformation() {
        assertEquals("FIVE-HOUR", UsageFormat.groupLabelFor(groupLabel = "Five-hour", providerName = "Claude"))
        assertEquals("CLAUDE PRO", UsageFormat.groupLabelFor(groupLabel = "Claude Pro", providerName = "Claude"))
    }

    @Test
    fun blankGroupLabelIsNeverShown() {
        assertEquals(null, UsageFormat.groupLabelFor(groupLabel = "", providerName = "Claude"))
        assertEquals(null, UsageFormat.groupLabelFor(groupLabel = "   ", providerName = "Claude"))
    }

    private fun provider(
        id: String,
        state: UsageState,
        groups: List<UsageGroup> = emptyList(),
    ): ProviderUsage = ProviderUsage.newBuilder()
        .setId(id)
        .setDisplayName(id)
        .setState(state)
        .addAllGroups(groups)
        .build()

    private fun emptyGroup(): UsageGroup = UsageGroup.newBuilder().setId("empty").build()

    private fun windowGroup(): UsageGroup = UsageGroup.newBuilder()
        .setId("g")
        .addWindows(
            UsageWindow.newBuilder()
                .setId("w")
                .setLabel("5-hour")
                .setUsedPercent(10.0)
                .setStatus(WindowStatus.WINDOW_STATUS_OK),
        )
        .build()
}
