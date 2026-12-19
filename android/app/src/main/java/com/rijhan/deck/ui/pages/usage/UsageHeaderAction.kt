package com.rijhan.deck.ui.pages.usage

import androidx.compose.runtime.Composable
import com.rijhan.deck.core.control.USAGE_ALL_LOCK_KEY
import com.rijhan.deck.core.control.refreshLockRemainingSeconds
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.UsageSnapshot
/**
 * Header action for the usage page: one refresh icon for all providers that can be refreshed.
 * It reads the same refresh-all lock the page uses and sends the refresh through [onRefreshAll].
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
    RefreshIconButton(
        label = "Refresh all providers",
        waitSeconds = wait,
        available = ready && targets.isNotEmpty(),
        onClick = { onRefreshAll(targets) },
        compact = true,
    )
}
