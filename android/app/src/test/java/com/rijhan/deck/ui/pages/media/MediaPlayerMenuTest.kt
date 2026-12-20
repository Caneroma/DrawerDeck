package com.rijhan.deck.ui.pages.media

import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.proto.PlaybackState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaPlayerMenuTest {
    private fun player(id: String, name: String, state: PlaybackState) = MediaPlayer.newBuilder()
        .setId(id)
        .setName(name)
        .setState(state)
        .build()

    private val players = listOf(
        player("a", "Spotify", PlaybackState.PLAYBACK_STATE_PAUSED),
        player("b", "", PlaybackState.PLAYBACK_STATE_PLAYING),
        player("c", "VLC", PlaybackState.PLAYBACK_STATE_STOPPED),
    )

    @Test
    fun entriesKeepTheHostOrderAndMarkOnlyTheActivePlayer() {
        val entries = playerMenuEntries(players, activeId = "b")
        assertEquals(listOf("a", "b", "c"), entries.map { it.id })
        assertEquals(listOf(false, true, false), entries.map { it.selected })
    }

    @Test
    fun blankNameReadsAsPlayer() {
        val entries = playerMenuEntries(players, activeId = "a")
        assertEquals("Player", entries[1].label)
        assertEquals("Spotify", entries[0].label)
    }

    @Test
    fun onlyAPlayingPlayerShowsThePlayingIndicator() {
        val entries = playerMenuEntries(players, activeId = "a")
        assertEquals(listOf(false, true, false), entries.map { it.playing })
    }

    @Test
    fun stateLabelsReadForTalkBack() {
        val entries = playerMenuEntries(players, activeId = "a")
        assertEquals(listOf("Paused", "Playing", "Stopped"), entries.map { it.stateLabel })
    }

    @Test
    fun unknownActiveIdSelectsTheFirstPlayer() {
        val entries = playerMenuEntries(players, activeId = "missing")
        assertEquals(listOf(true, false, false), entries.map { it.selected })
        assertEquals("Spotify", activePlayerLabel(players, activeId = "missing"))
    }

    @Test
    fun activePlayerLabelIsTheSelectedPlayersName() {
        assertEquals("Spotify", activePlayerLabel(players, activeId = "a"))
        assertEquals("Player", activePlayerLabel(players, activeId = "b"))
    }

    @Test
    fun noPlayersGiveAnEmptyMenuAndLabel() {
        assertTrue(playerMenuEntries(emptyList(), activeId = "a").isEmpty())
        assertEquals("", activePlayerLabel(emptyList(), activeId = "a"))
    }

    @Test
    fun dropdownOnlyShowsWithSeveralPlayers() {
        assertFalse(showPlayerDropdown(0))
        assertFalse(showPlayerDropdown(1))
        assertTrue(showPlayerDropdown(2))
    }

    @Test
    fun anEmptyPlayerListHasNoPillLabelAndNoSelection() {
        assertFalse(showPlayerDropdown(0))
        assertEquals(null, resolvedActivePlayerId(emptyList(), activeId = "a"))
        assertEquals("", activePlayerLabel(emptyList(), activeId = "a"))
        assertTrue(playerMenuEntries(emptyList(), activeId = "a").isEmpty())
    }
}
