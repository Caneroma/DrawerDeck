package com.rijhan.deck.ui.pages.media

import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.proto.PlaybackState

/** Shown in place of a player with no name. */
const val MEDIA_PLAYER_FALLBACK_NAME = "Player"

/** One row of the player dropdown, built from the host's player list. */
data class PlayerMenuEntry(
    val id: String,
    val label: String,
    val state: PlaybackState,
    val selected: Boolean,
) {
    val playing: Boolean get() = state == PlaybackState.PLAYBACK_STATE_PLAYING
    val stateLabel: String get() = playerStateLabel(state)
}

/** The dropdown lists players only when there is a choice. One player shows its name as text. */
fun showPlayerDropdown(playerCount: Int): Boolean = playerCount > 1

/**
 * The player the page shows: the host's active id when it is in the list, otherwise the first
 * player. Null when there are no players.
 */
fun resolvedActivePlayerId(players: List<MediaPlayer>, activeId: String): String? {
    if (players.isEmpty()) return null
    return players.firstOrNull { it.id == activeId }?.id ?: players.first().id
}

/** Menu rows in the host's order. The shown player is marked selected. */
fun playerMenuEntries(players: List<MediaPlayer>, activeId: String): List<PlayerMenuEntry> {
    val selected = resolvedActivePlayerId(players, activeId)
    return players.map { player ->
        PlayerMenuEntry(
            id = player.id,
            label = player.name.takeIf { it.isNotBlank() } ?: MEDIA_PLAYER_FALLBACK_NAME,
            state = player.state,
            selected = player.id == selected,
        )
    }
}

/** The name on the dropdown pill, or the only player's name. Empty when there are no players. */
fun activePlayerLabel(players: List<MediaPlayer>, activeId: String): String =
    playerMenuEntries(players, activeId).firstOrNull { it.selected }?.label.orEmpty()

fun playerStateLabel(state: PlaybackState): String = when (state) {
    PlaybackState.PLAYBACK_STATE_PLAYING -> "Playing"
    PlaybackState.PLAYBACK_STATE_PAUSED -> "Paused"
    else -> "Stopped"
}
