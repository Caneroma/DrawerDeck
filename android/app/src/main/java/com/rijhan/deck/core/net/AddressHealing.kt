package com.rijhan.deck.core.net

/**
 * Rules for keeping a paired PC's saved addresses current after its LAN address
 * changes. A discovered address is only a candidate: the TLS pin check still
 * decides whether it is the PC.
 */
object AddressHealing {
    /** How long the connection must stay out of Ready before discovery starts. */
    const val DISCOVERY_DELAY_MS = 5_000L

    /** Upper bound on the saved address list. */
    const val MAX_ADDRESSES = 8

    /**
     * Discovered addresses first, in discovered order, then saved addresses that
     * are not already present. Blank entries are dropped, duplicates removed, and
     * the result is capped at [cap].
     */
    fun mergeAddresses(
        stored: List<String>,
        discovered: List<String>,
        cap: Int = MAX_ADDRESSES,
    ): List<String> {
        val merged = LinkedHashSet<String>()
        for (address in discovered) {
            val trimmed = address.trim()
            if (trimmed.isNotEmpty()) merged.add(trimmed)
        }
        for (address in stored) {
            val trimmed = address.trim()
            if (trimmed.isNotEmpty()) merged.add(trimmed)
        }
        return merged.take(cap.coerceAtLeast(0))
    }
}
