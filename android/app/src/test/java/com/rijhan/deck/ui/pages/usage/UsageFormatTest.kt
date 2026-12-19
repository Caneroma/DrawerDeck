package com.rijhan.deck.ui.pages.usage

import com.rijhan.deck.proto.ProviderUsage
import com.rijhan.deck.proto.UsageGroup
import com.rijhan.deck.proto.UsageState
import com.rijhan.deck.proto.UsageWindow
import com.rijhan.deck.proto.WindowStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class UsageFormatTest {
    @Test
    fun freshnessHandlesMissingAndFutureTimestamps() {
        assertEquals("No successful update yet", UsageFormat.freshness(0, 10_000))
        assertEquals("No successful update yet", UsageFormat.freshness(-5, 10_000))
        assertEquals("No successful update yet", UsageFormat.freshness(0, 10_000, stale = true))
        assertEquals("Updated just now", UsageFormat.freshness(10_000, 9_000))
        assertEquals("Updated just now", UsageFormat.freshness(10_000, 10_000))
    }

    @Test
    fun freshnessFormatsSecondsMinutesHoursAndDays() {
        val t = 1_700_000_000_000L
        assertEquals("Updated just now", UsageFormat.freshness(t, t + 1_000))
        assertEquals("Updated 1s ago", UsageFormat.freshness(t, t + 1_001))
        assertEquals("Updated 12s ago", UsageFormat.freshness(t, t + 12_900))
        assertEquals("Updated 45s ago", UsageFormat.freshness(t, t + 45_900))
        assertEquals("Updated 59s ago", UsageFormat.freshness(t, t + 59_999))
        assertEquals("Updated 1m ago", UsageFormat.freshness(t, t + 60_000))
        assertEquals("Updated 4m ago", UsageFormat.freshness(t, t + 4 * 60_000 + 30_000))
        assertEquals("Updated 59m ago", UsageFormat.freshness(t, t + 3_599_999))
        assertEquals("Updated 1h ago", UsageFormat.freshness(t, t + 3_600_000))
        assertEquals("Updated 23h ago", UsageFormat.freshness(t, t + 86_399_999))
        assertEquals("Updated 1d ago", UsageFormat.freshness(t, t + 86_400_000))
        assertEquals("Updated 2d ago", UsageFormat.freshness(t, t + 2 * 86_400_000 + 123))
    }

    @Test
    fun freshnessAppendsStaleSuffixOnlyWhenThereIsAnUpdate() {
        val t = 1_700_000_000_000L
        assertEquals("Updated just now (stale)", UsageFormat.freshness(t, t + 500, stale = true))
        assertEquals("Updated 12s ago (stale)", UsageFormat.freshness(t, t + 12_500, stale = true))
        assertEquals("Updated 4m ago (stale)", UsageFormat.freshness(t, t + 4 * 60_000, stale = true))
        assertEquals("Updated 2d ago (stale)", UsageFormat.freshness(t, t + 2 * 86_400_000, stale = true))
    }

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
        assertEquals("Stale", UsageFormat.statusLabel(UsageState.USAGE_STATE_STALE))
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
    fun waitAndNextCheckLabelsReadPlainly() {
        assertEquals("Wait 42s", UsageFormat.waitLabel(42))
        assertEquals("Wait 1m 05s", UsageFormat.waitLabel(65))
        assertEquals("Next check in 4m 12s", UsageFormat.nextCheckLabel(nextRefreshAtMs = 252_000L, nowMs = 0L))
        assertEquals("Next check in 1s", UsageFormat.nextCheckLabel(nextRefreshAtMs = 1_001L, nowMs = 1_000L))
        assertNull(UsageFormat.nextCheckLabel(nextRefreshAtMs = 1_000L, nowMs = 1_000L))
        assertNull(UsageFormat.nextCheckLabel(nextRefreshAtMs = 0L, nowMs = 1_000L))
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
    fun refreshAllAsksOnlyProvidersThatAreNotNotAvailable() {
        val providers = listOf(
            provider("claude", UsageState.USAGE_STATE_OK, groups = listOf(windowGroup())),
            provider("opencode", UsageState.USAGE_STATE_AUTH_REQUIRED),
            provider("", UsageState.USAGE_STATE_ERROR),
            provider("antigravity", UsageState.USAGE_STATE_ERROR),
        )
        assertEquals(listOf("claude", "antigravity"), UsageFormat.refreshAllTargets(providers))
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
