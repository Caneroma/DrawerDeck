package com.rijhan.deck.ui.pages.usage

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.core.control.USAGE_ALL_LOCK_KEY
import com.rijhan.deck.core.control.refreshLockRemainingSeconds
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.ProviderUsage
import com.rijhan.deck.proto.UsageSnapshot
import com.rijhan.deck.proto.UsageState
import com.rijhan.deck.proto.UsageWindow
import com.rijhan.deck.proto.WindowStatus
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.DeckInfoBanner
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.rememberQuietActionWidth
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.Meter
import com.rijhan.deck.ui.components.StatusBadge
import com.rijhan.deck.ui.components.usageLevelColor
import com.rijhan.deck.ui.layout.columnsFor
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning
import java.util.Locale
import kotlinx.coroutines.delay

private val ProviderCardMinWidthDp = 300
private val CompactRowShape = RoundedCornerShape(16.dp)
/** Widest countdown label; sets the minimum width of refresh buttons so they do not jump. */
private const val LongestWaitLabel = "Wait 1m 05s"

private val WaitLabelStyle = DeckMonoNumeric.copy(
    fontSize = 14.sp,
    lineHeight = 18.sp,
    fontWeight = FontWeight.Medium,
)

@Composable
fun UsagePage(
    usage: UsageSnapshot?,
    connection: ConnectionState,
    refreshLocks: Map<String, Long>,
    onRefresh: (String) -> Unit,
    onRefreshAll: (List<String>) -> Unit,
    modifier: Modifier = Modifier,
) {
    val nowMs by produceState(System.currentTimeMillis(), usage?.fetchedAtMs) {
        while (true) {
            value = System.currentTimeMillis()
            delay(1000)
        }
    }
    val ready = connection is ConnectionState.Ready
    val providers = usage?.providersList.orEmpty()
    val sorted = UsageFormat.sortProviders(providers)
    val refreshAllTargets = UsageFormat.refreshAllTargets(providers)
    val allWait = refreshLockRemainingSeconds(
        nowMs = nowMs,
        lockedUntilMs = refreshLocks[USAGE_ALL_LOCK_KEY] ?: 0L,
    )

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val columns = columnsFor(
            contentWidthDp = (maxWidth - DeckSpacing.screenGutter * 2).value.toInt(),
            minCardDp = ProviderCardMinWidthDp,
        )

        LazyVerticalGrid(
            columns = GridCells.Fixed(columns),
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.screenGutter,
                top = DeckSpacing.md,
                bottom = DeckSpacing.xxl,
            ),
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
        ) {
            item(
                key = "usage-header",
                span = { GridItemSpan(maxLineSpan) },
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = DeckSpacing.xxs),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    Text(
                        text = "Agent usage",
                        style = MaterialTheme.typography.titleLarge,
                        color = DeckText,
                        modifier = Modifier.weight(1f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    DeckQuietButton(
                        text = if (allWait > 0) UsageFormat.waitLabel(allWait) else "Refresh all",
                        onClick = { onRefreshAll(refreshAllTargets) },
                        enabled = ready && allWait == 0 && refreshAllTargets.isNotEmpty(),
                        tone = DeckButtonTone.Accent,
                        minWidth = rememberQuietActionWidth(LongestWaitLabel, WaitLabelStyle),
                        labelStyle = if (allWait > 0) WaitLabelStyle else null,
                    )
                }
            }

            if (usage == null) {
                item(
                    key = "usage-empty",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    EmptyState(
                        title = "No usage yet",
                        body = "Connect to your PC and keep this page open. " +
                            "Usage appears as soon as the host refreshes.",
                    )
                }
            } else if (providers.isEmpty()) {
                item(
                    key = "usage-no-providers",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    EmptyState(
                        title = "No providers reported",
                        body = "The host did not include any usage providers in its latest snapshot.",
                    )
                }
            } else {
                itemsIndexed(
                    items = sorted,
                    key = { index, provider ->
                        if (provider.id.isNotBlank()) provider.id else "provider-$index"
                    },
                ) { _, provider ->
                    val wait = refreshLockRemainingSeconds(
                        nowMs = nowMs,
                        lockedUntilMs = refreshLocks[provider.id] ?: 0L,
                    )
                    when (UsageFormat.providerRow(provider)) {
                        UsageFormat.ProviderRow.NOT_AVAILABLE -> NotAvailableRow(
                            provider = provider,
                            waitSeconds = wait,
                            ready = ready,
                            onCheckAgain = { onRefresh(provider.id) },
                        )
                        UsageFormat.ProviderRow.FULL_CARD -> ProviderCard(
                            provider = provider,
                            nowMs = nowMs,
                            waitSeconds = wait,
                            ready = ready,
                            onRefresh = { onRefresh(provider.id) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun NotAvailableRow(
    provider: ProviderUsage,
    waitSeconds: Int,
    ready: Boolean,
    onCheckAgain: () -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = CompactRowShape,
        color = DeckSurface,
        border = BorderStroke(1.dp, DeckHairline),
    ) {
        Row(
            modifier = Modifier.padding(
                start = DeckSpacing.lg,
                end = DeckSpacing.sm,
                top = DeckSpacing.sm,
                bottom = DeckSpacing.sm,
            ),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    Text(
                        text = provider.displayName.ifBlank {
                            provider.id.ifBlank { "Provider" }
                        },
                        style = MaterialTheme.typography.titleSmall,
                        color = DeckText,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    StatusBadge(
                        text = "Not available",
                        color = DeckFaintMuted,
                    )
                }
                Text(
                    text = provider.message.ifBlank { "Not set up on this PC." },
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            DeckQuietButton(
                text = if (waitSeconds > 0) UsageFormat.waitLabel(waitSeconds) else "Check again",
                onClick = onCheckAgain,
                enabled = ready && waitSeconds == 0,
                tone = DeckButtonTone.Accent,
                compact = true,
                minWidth = rememberQuietActionWidth(LongestWaitLabel, WaitLabelStyle),
                labelStyle = if (waitSeconds > 0) WaitLabelStyle else null,
            )
        }
    }
}

@Composable
private fun ProviderCard(
    provider: ProviderUsage,
    nowMs: Long,
    waitSeconds: Int,
    ready: Boolean,
    onRefresh: () -> Unit,
) {
    val badgeColor = when (provider.state) {
        UsageState.USAGE_STATE_OK -> DeckSuccess
        UsageState.USAGE_STATE_STALE -> DeckWarning
        UsageState.USAGE_STATE_AUTH_REQUIRED,
        UsageState.USAGE_STATE_UNAVAILABLE,
        UsageState.USAGE_STATE_ERROR,
        -> DeckDanger
        UsageState.USAGE_STATE_UNSPECIFIED,
        UsageState.UNRECOGNIZED,
        -> DeckMuted
    }
    val freshness = UsageFormat.freshness(
        updatedAtMs = provider.updatedAtMs,
        nowMs = nowMs,
        stale = provider.state == UsageState.USAGE_STATE_STALE,
    )
    val nextCheck = UsageFormat.nextCheckLabel(provider.nextRefreshAtMs, nowMs)
    val message = provider.message
    val bannerText = when {
        provider.state == UsageState.USAGE_STATE_OK -> null
        message.isNotBlank() -> message
        provider.state == UsageState.USAGE_STATE_STALE -> "Showing last known data"
        else -> null
    }
    val bannerColor = when (provider.state) {
        UsageState.USAGE_STATE_STALE -> DeckWarning
        UsageState.USAGE_STATE_AUTH_REQUIRED,
        UsageState.USAGE_STATE_UNAVAILABLE,
        UsageState.USAGE_STATE_ERROR,
        -> DeckDanger
        else -> DeckMuted
    }
    val hasWindows = provider.groupsList.any { it.windowsList.isNotEmpty() }

    DeckCard(
        modifier = Modifier.fillMaxWidth(),
        contentPadding = PaddingValues(DeckSpacing.xl),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
            ) {
                if (provider.plan.isNotBlank()) {
                    DeckMicroLabel(text = provider.plan)
                }
                Text(
                    text = provider.displayName.ifBlank {
                        provider.id.ifBlank { "Provider" }
                    },
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            StatusBadge(
                text = UsageFormat.statusLabel(provider.state),
                color = badgeColor,
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
            ) {
                Text(
                    text = freshness,
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                )
                if (nextCheck != null) {
                    Text(
                        text = nextCheck,
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckFaintMuted,
                    )
                }
            }
            DeckQuietButton(
                text = if (waitSeconds > 0) UsageFormat.waitLabel(waitSeconds) else "Refresh",
                onClick = onRefresh,
                enabled = ready && waitSeconds == 0,
                tone = DeckButtonTone.Accent,
                compact = true,
                minWidth = rememberQuietActionWidth(LongestWaitLabel, WaitLabelStyle),
                labelStyle = if (waitSeconds > 0) WaitLabelStyle else null,
            )
        }

        if (bannerText != null) {
            DeckInfoBanner(
                text = bannerText,
                color = bannerColor,
            )
        }

        if (!hasWindows) {
            if (provider.state == UsageState.USAGE_STATE_OK) {
                Text(
                    text = "No limits reported.",
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                )
            }
        } else {
            provider.groupsList.forEach { group ->
                if (group.windowsList.isEmpty()) return@forEach
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                ) {
                    if (group.label.isNotBlank()) {
                        DeckMicroLabel(text = group.label.uppercase(Locale.US))
                    }
                    group.windowsList.forEach { window ->
                        WindowRow(window = window, nowMs = nowMs)
                    }
                }
            }
        }
    }
}

@Composable
private fun WindowRow(
    window: UsageWindow,
    nowMs: Long,
) {
    val levelColor = usageLevelColor(window.usedPercent, window.status)
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = window.label.ifBlank { window.id.ifBlank { "Usage" } },
                style = MaterialTheme.typography.titleSmall,
                color = DeckText,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = UsageFormat.usedLabel(window.usedPercent),
                style = DeckMonoNumeric,
                color = levelColor,
                maxLines = 1,
            )
        }
        Meter(
            usedPercent = window.usedPercent,
            status = window.status,
            modifier = Modifier.fillMaxWidth(),
        )
        if (window.status == WindowStatus.WINDOW_STATUS_LIMIT_REACHED) {
            val reset = if (window.resetsAtMs > 0L) {
                " · " + UsageFormat.resetCountdown(window.resetsAtMs, nowMs)
            } else {
                ""
            }
            Text(
                text = "Limit reached$reset",
                style = MaterialTheme.typography.labelSmall,
                color = DeckDanger,
            )
        } else {
            Text(
                text = UsageFormat.resetCountdown(window.resetsAtMs, nowMs),
                style = MaterialTheme.typography.labelSmall,
                color = DeckMuted,
            )
        }
    }
}
