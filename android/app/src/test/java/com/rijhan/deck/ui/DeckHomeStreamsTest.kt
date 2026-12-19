package com.rijhan.deck.ui

import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.proto.Stream
import org.junit.Assert.assertEquals
import org.junit.Test

class DeckHomeStreamsTest {
    @Test
    fun mediaPageWatchesOnlyTheMediaStream() {
        assertEquals(setOf(Stream.STREAM_MEDIA), streamsFor(PageType.MEDIA))
    }

    @Test
    fun existingPagesKeepTheirStreams() {
        assertEquals(setOf(Stream.STREAM_USAGE), streamsFor(PageType.USAGE))
        assertEquals(setOf(Stream.STREAM_MACROS), streamsFor(PageType.MACROS))
        assertEquals(setOf(Stream.STREAM_SYSTEM), streamsFor(PageType.SYSTEM))
        assertEquals(emptySet<Stream>(), streamsFor(PageType.TOUCHPAD))
        assertEquals(emptySet<Stream>(), streamsFor(PageType.KEYBOARD))
    }
}
