package com.rijhan.deck.core.pages

import com.rijhan.deck.proto.HostConfig

/** Keeps the last page layout each paired PC sent, so the tabs are right while offline. */
interface HostLayoutCache {
    suspend fun load(hostId: String): HostConfig?
    suspend fun save(hostId: String, layout: HostConfig)

    /** Used when no cache is wired, such as in JVM tests. Nothing is stored. */
    object None : HostLayoutCache {
        override suspend fun load(hostId: String): HostConfig? = null
        override suspend fun save(hostId: String, layout: HostConfig) = Unit
    }
}
