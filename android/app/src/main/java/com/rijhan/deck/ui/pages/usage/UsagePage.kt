package com.rijhan.deck.ui.pages.usage

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.ProviderUsage
import com.rijhan.deck.proto.UsageSnapshot
import com.rijhan.deck.proto.UsageState
import com.rijhan.deck.proto.UsageWindow
import com.rijhan.deck.proto.WindowStatus
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.Meter
import com.rijhan.deck.ui.components.StatusBadge
import com.rijhan.deck.ui.components.usageLevelColor
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning
import java.util.Locale
import kotlinx.coroutines.delay

@Composable
fun UsagePage(
    usage: UsageSnapshot?,
    connection: ConnectionState,
    onRefresh: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val nowMs by produceState(System.currentTimeMillis(), usage?.fetchedAtMs) {
        while (true) {
            value = System.currentTimeMillis()
            delay(1000)
        }
    }
    val ready = connection is ConnectionState.Ready

    LazyColumn(
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "usage-header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Agent usage",
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                    modifier = Modifier.weight(1f),
                )
                TextButton(
                    onClick = { onRefresh(null) },
                    enabled = ready,
                ) {
                    Text("Refresh all")
                }
            }
        }

        if (usage == null) {
            item(key = "usage-empty") {
                EmptyState(
                    title = "No usage yet",
                    body = "Connect to your PC and keep this page open. " +
                        "Usage appears as soon as the host refreshes.",
                )
            }
        } else if (usage.providersList.isEmpty()) {
            item(key = "usage-no-providers") {
                EmptyState(
                    title = "No providers reported",
                    body = "The host did not include any usage providers in its latest snapshot.",
                )
            }
        } else {
            itemsIndexed(
                items = usage.providersList,
                key = { index, provider ->
                    if (provider.id.isNotBlank()) provider.id else "provider-$index"
                },
            ) { _, provider ->
                ProviderCard(
                    provider = provider,
                    nowMs = nowMs,
                    ready = ready,
                    onRefresh = onRefresh,
                )
            }
        }
    }
}

@Composable
private fun ProviderCard(
    provider: ProviderUsage,
    nowMs: Long,
    ready: Boolean,
    onRefresh: (String?) -> Unit,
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

    DeckCard(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = provider.displayName.ifBlank {
                        provider.id.ifBlank { "Provider" }
                    },
                    style = MaterialTheme.typography.titleMedium,
                    color = DeckText,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (provider.plan.isNotBlank()) {
                    Text(
                        text = provider.plan,
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckMuted,
                        maxLines = 1,
                    )
                }
            }
            Spacer(modifier = Modifier.width(2.dp))
            StatusBadge(
                text = UsageFormat.statusLabel(provider.state),
                color = badgeColor,
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = freshness,
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                modifier = Modifier.weight(1f),
            )
            TextButton(
                onClick = { onRefresh(provider.id) },
                enabled = ready,
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
            ) {
                Text("Refresh")
            }
        }

        if (bannerText != null) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                color = bannerColor.copy(alpha = 0.12f),
                shape = RoundedCornerShape(10.dp),
                border = BorderStroke(1.dp, bannerColor.copy(alpha = 0.3f)),
            ) {
                Text(
                    text = bannerText,
                    style = MaterialTheme.typography.bodySmall,
                    color = bannerColor,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                )
            }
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
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (group.label.isNotBlank()) {
                        Text(
                            text = group.label.uppercase(Locale.US),
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.Medium,
                            letterSpacing = 0.8.sp,
                            color = DeckMuted,
                        )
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
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = window.label.ifBlank { window.id.ifBlank { "Usage" } },
                style = MaterialTheme.typography.titleSmall,
                color = DeckText,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = UsageFormat.usedLabel(window.usedPercent),
                style = DeckMonoSmall,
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
