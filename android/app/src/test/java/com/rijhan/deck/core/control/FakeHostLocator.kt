package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.HostLocator
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow

/** Test double for [HostLocator]: the test decides what each discovery pass reports. */
class FakeHostLocator : HostLocator {
    val requestedIds = mutableListOf<String>()
    var cancellations = 0
    private val source = MutableSharedFlow<List<String>>(extraBufferCapacity = 16)

    override fun candidates(hostId: String): Flow<List<String>> = flow {
        requestedIds += hostId
        try {
            emitAll(source)
        } finally {
            cancellations++
        }
    }

    /** Reports a discovery result to the active collector, if one is subscribed. */
    fun report(addresses: List<String>) {
        check(source.tryEmit(addresses)) { "discovery buffer unexpectedly full" }
    }
}
