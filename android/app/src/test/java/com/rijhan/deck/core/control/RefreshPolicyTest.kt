package com.rijhan.deck.core.control

import org.junit.Test
import org.junit.Assert.assertEquals

class RefreshPolicyTest {
    @Test
    fun offlineSkipsAtOnce() {
        assertEquals(
            RefreshDecision.Skip(RefreshSkip.OFFLINE),
            RefreshPolicy.decide(RefreshPage.MEDIA, 0L, 10_000L, 0L, ready = false, hasTargets = true),
        )
    }

    @Test
    fun usageWithoutRefreshableProvidersSkips() {
        assertEquals(
            RefreshDecision.Skip(RefreshSkip.NOTHING_TO_REFRESH),
            RefreshPolicy.decide(RefreshPage.USAGE, 0L, 10_000L, 0L, ready = true, hasTargets = false),
        )
    }

    @Test
    fun usageDuringCooldownSkipsWithTheWaitLeft() {
        assertEquals(
            RefreshDecision.Skip(RefreshSkip.COOLDOWN, waitMs = 31_000L),
            RefreshPolicy.decide(RefreshPage.USAGE, 0L, 10_000L, 41_000L, ready = true, hasTargets = true),
        )
    }

    @Test
    fun cooldownEndingNowStarts() {
        assertEquals(
            RefreshDecision.Start(timeoutMs = 4_000L),
            RefreshPolicy.decide(RefreshPage.USAGE, 0L, 10_000L, 10_000L, ready = true, hasTargets = true),
        )
    }

    @Test
    fun cooldownDoesNotApplyToOtherPages() {
        for (page in listOf(RefreshPage.SYSTEM, RefreshPage.MACROS, RefreshPage.MEDIA)) {
            assertEquals(
                RefreshDecision.Start(timeoutMs = 4_000L),
                RefreshPolicy.decide(page, 0L, 10_000L, 41_000L, ready = true, hasTargets = true),
            )
        }
    }

    @Test
    fun pullsWithinOneSecondOfTheLastStartAreSkipped() {
        assertEquals(
            RefreshDecision.Skip(RefreshSkip.TOO_SOON),
            RefreshPolicy.decide(RefreshPage.SYSTEM, 9_500L, 10_000L, 0L, ready = true, hasTargets = true),
        )
    }

    @Test
    fun pullAfterTheIntervalStarts() {
        assertEquals(
            RefreshDecision.Start(timeoutMs = 4_000L),
            RefreshPolicy.decide(RefreshPage.SYSTEM, 9_000L, 10_000L, 0L, ready = true, hasTargets = true),
        )
    }

    @Test
    fun clockMovingBackwardsDoesNotBlockPulls() {
        assertEquals(
            RefreshDecision.Start(timeoutMs = 4_000L),
            RefreshPolicy.decide(RefreshPage.MACROS, 11_000L, 10_000L, 0L, ready = true, hasTargets = true),
        )
    }

    @Test
    fun spinnerRunsUntilTheTimeoutWhenNothingArrives() {
        assertEquals(4_000L, RefreshPolicy.spinnerRemainingMs(10_000L, 10_000L, startKey = 1L, currentKey = 1L))
        assertEquals(1_500L, RefreshPolicy.spinnerRemainingMs(10_000L, 12_500L, startKey = 1L, currentKey = 1L))
        assertEquals(0L, RefreshPolicy.spinnerRemainingMs(10_000L, 14_000L, startKey = 1L, currentKey = 1L))
        assertEquals(0L, RefreshPolicy.spinnerRemainingMs(10_000L, 20_000L, startKey = 1L, currentKey = 1L))
    }

    @Test
    fun spinnerStopsAsSoonAsFreshDataArrives() {
        assertEquals(0L, RefreshPolicy.spinnerRemainingMs(10_000L, 10_100L, startKey = 1L, currentKey = 2L))
    }

    @Test
    fun nullKeysCompareEqualUntilDataArrives() {
        assertEquals(4_000L, RefreshPolicy.spinnerRemainingMs(10_000L, 10_000L, startKey = null, currentKey = null))
        assertEquals(0L, RefreshPolicy.spinnerRemainingMs(10_000L, 10_000L, startKey = null, currentKey = 5L))
    }

    @Test
    fun cooldownWaitRoundsUpToWholeSeconds() {
        assertEquals(1, RefreshPolicy.cooldownSeconds(1L))
        assertEquals(31, RefreshPolicy.cooldownSeconds(30_001L))
        assertEquals(30, RefreshPolicy.cooldownSeconds(30_000L))
    }
}
