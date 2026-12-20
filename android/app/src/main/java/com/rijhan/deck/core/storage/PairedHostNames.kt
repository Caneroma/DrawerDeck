package com.rijhan.deck.core.storage

import com.rijhan.deck.core.net.PairedHost

/** Keeps the display name of a stored PC in step with the name it announces. */
object PairedHostNames {
    /**
     * Returns [stored] itself when the announced name is blank or already
     * matches, so callers can skip the write. Otherwise returns a copy with
     * the trimmed announced name. Identity and fingerprint never change.
     */
    fun refreshed(stored: PairedHost, announced: String): PairedHost {
        val name = announced.trim()
        if (name.isEmpty() || name == stored.hostName) return stored
        return stored.copy(hostName = name)
    }
}
