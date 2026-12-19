package com.rijhan.deck.ui.pages.usage

import com.rijhan.deck.proto.ProviderUsage
import com.rijhan.deck.proto.UsageState
import java.util.Locale
import kotlin.math.max

/** Pure formatting helpers for the Usage page. No Compose or Android dependencies. */
object UsageFormat {
    fun freshness(updatedAtMs: Long, nowMs: Long, stale: Boolean = false): String {
        if (updatedAtMs <= 0L) return "No successful update yet"
        val diff = nowMs - updatedAtMs
        val base = when {
            diff <= 1_000L -> "Updated just now"
            diff < 60_000L -> "Updated ${max(1L, diff / 1_000L)}s ago"
            diff < 3_600_000L -> "Updated ${diff / 60_000L}m ago"
            diff < 86_400_000L -> "Updated ${diff / 3_600_000L}h ago"
            else -> "Updated ${diff / 86_400_000L}d ago"
        }
        return if (stale) "$base (stale)" else base
    }

    fun resetCountdown(resetsAtMs: Long, nowMs: Long): String {
        if (resetsAtMs <= 0L) return "Reset time unknown"
        val diff = resetsAtMs - nowMs
        if (diff <= 0L) return "Resetting now"
        return when {
            diff < 60_000L -> {
                val secs = max(1L, (diff + 999L) / 1_000L)
                "Resets in ${secs}s"
            }
            diff < 3_600_000L -> "Resets in ${diff / 60_000L}m"
            diff < 86_400_000L -> {
                val h = diff / 3_600_000L
                val m = (diff % 3_600_000L) / 60_000L
                if (m == 0L) "Resets in ${h}h" else "Resets in ${h}h ${m}m"
            }
            else -> {
                val d = diff / 86_400_000L
                val h = (diff % 86_400_000L) / 3_600_000L
                if (h == 0L) "Resets in ${d}d" else "Resets in ${d}d ${h}h"
            }
        }
    }

    fun usedLabel(usedPercent: Double): String {
        val clamped = when {
            usedPercent.isNaN() -> 0.0
            else -> usedPercent.coerceIn(0.0, 100.0)
        }
        val formatted = String.format(Locale.US, "%.1f", clamped).removeSuffix(".0")
        return "$formatted% used"
    }

    fun durationShort(ms: Long): String = when {
        ms <= 0L -> "0s"
        ms < 60_000L -> "${ms / 1_000L}s"
        ms < 3_600_000L -> "${ms / 60_000L}m"
        else -> "${ms / 3_600_000L}h"
    }

    /** "42s", "4m 12s" or "1h 05m" for a whole number of seconds. Seconds are padded once minutes show. */
    fun countdown(seconds: Int): String {
        val total = max(0, seconds)
        return when {
            total < 60 -> "${total}s"
            total < 3_600 -> "${total / 60}m ${(total % 60).toString().padStart(2, '0')}s"
            else -> "${total / 3_600}h ${((total % 3_600) / 60).toString().padStart(2, '0')}m"
        }
    }

    /** Label for a locked refresh button: "Wait 42s", "Wait 1m 05s". */
    fun waitLabel(seconds: Int): String = "Wait ${countdown(seconds)}"

    /** "Next check in 4m 12s" while the host's next scheduled check is in the future. */
    fun nextCheckLabel(nextRefreshAtMs: Long, nowMs: Long): String? {
        if (nextRefreshAtMs <= nowMs) return null
        val seconds = ((nextRefreshAtMs - nowMs + 999L) / 1_000L).toInt()
        return "Next check in ${countdown(seconds)}"
    }

    /** Layout for one provider: a full card, or a compact row for providers that are not available. */
    enum class ProviderRow { FULL_CARD, NOT_AVAILABLE }

    /**
     * A provider is not available when the host reports it as missing or signed
     * out and it has no windows to show.
     */
    fun isNotAvailable(provider: ProviderUsage): Boolean {
        val missing = provider.state == UsageState.USAGE_STATE_UNAVAILABLE ||
            provider.state == UsageState.USAGE_STATE_AUTH_REQUIRED
        return missing && provider.groupsList.none { it.windowsList.isNotEmpty() }
    }

    fun providerRow(provider: ProviderUsage): ProviderRow =
        if (isNotAvailable(provider)) ProviderRow.NOT_AVAILABLE else ProviderRow.FULL_CARD

    /** Providers with data keep the host order; not-available providers move after them. */
    fun sortProviders(providers: List<ProviderUsage>): List<ProviderUsage> =
        providers.sortedBy { if (providerRow(it) == ProviderRow.NOT_AVAILABLE) 1 else 0 }

    /** Ids for "Refresh all": every provider that is not in the not-available state. */
    fun refreshAllTargets(providers: List<ProviderUsage>): List<String> =
        providers
            .filter { providerRow(it) == ProviderRow.FULL_CARD }
            .map { it.id }
            .filter { it.isNotBlank() }

    fun statusLabel(state: UsageState): String = when (state) {
        UsageState.USAGE_STATE_OK -> "Live"
        UsageState.USAGE_STATE_STALE -> "Stale"
        UsageState.USAGE_STATE_AUTH_REQUIRED -> "Sign in needed"
        UsageState.USAGE_STATE_UNAVAILABLE -> "Unavailable"
        UsageState.USAGE_STATE_ERROR -> "Error"
        UsageState.USAGE_STATE_UNSPECIFIED, UsageState.UNRECOGNIZED -> "Waiting"
    }
}
