package com.rijhan.deck.ui.pages.usage

import androidx.compose.runtime.Composable
import com.rijhan.deck.core.control.USAGE_ALL_LOCK_KEY
import com.rijhan.deck.core.control.refreshLockRemainingSeconds
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.UsageSnapshot
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.rememberQuietActionWidth

/**
 * Header action for the usage page. Shown in the shell header, it reads the same
 * refresh-all lock the page uses and sends the refresh through [onRefreshAll].
 * Task 29 swaps the control for a refresh icon; the shell only passes this composable through.
 */
@Composable
fun UsageHeaderAction(
    usage: UsageSnapshot?,
    connection: ConnectionState,
    refreshLocks: Map<String, Long>,
    onRefreshAll: (List<String>) -> Unit,
) {
    val nowMs = rememberUsageNowMs(usage?.fetchedAtMs)
    val ready = connection is ConnectionState.Ready
    val targets = UsageFormat.refreshAllTargets(usage?.providersList.orEmpty())
    val wait = refreshLockRemainingSeconds(
        nowMs = nowMs,
        lockedUntilMs = refreshLocks[USAGE_ALL_LOCK_KEY] ?: 0L,
    )
    DeckQuietButton(
        text = if (wait > 0) UsageFormat.waitLabel(wait) else "Refresh all",
        onClick = { onRefreshAll(targets) },
        enabled = ready && wait == 0 && targets.isNotEmpty(),
        tone = DeckButtonTone.Accent,
        compact = true,
        minWidth = rememberQuietActionWidth(LongestWaitLabel, WaitLabelStyle),
        labelStyle = if (wait > 0) WaitLabelStyle else null,
    )
}
