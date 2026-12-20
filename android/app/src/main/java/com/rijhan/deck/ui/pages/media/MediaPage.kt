package com.rijhan.deck.ui.pages.media

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.ui.components.DeckSpinner
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing

/**
 * The Media page: what the PC is playing and its controls. [media] is the latest snapshot from
 * the media stream (null until the first one), [receivedAtMs] is the phone clock when it came in.
 * [onControl] sends a media control, [onInput] sends the volume key chords, and [loadArtwork]
 * fetches artwork bytes by id. Nothing here blocks on the network. The track never scrolls: its
 * sizes come from [MediaLayout].
 */
@Composable
fun MediaPage(
    media: MediaSnapshot?,
    receivedAtMs: Long,
    connection: ConnectionState,
    haptics: Boolean,
    onControl: (MediaControlRequest) -> Unit,
    onInput: (InputEvent) -> Unit,
    loadArtwork: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
) {
    val ready = connection is ConnectionState.Ready
    val haptic = rememberHaptic(haptics)
    val gutter = DeckSpacing.screenGutter
    Column(modifier = modifier.fillMaxSize()) {
        if (!ready) {
            Text(
                text = "Waiting for the host connection to become ready.",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                modifier = Modifier.padding(horizontal = gutter, vertical = DeckSpacing.sm),
            )
        }
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (val screen = mediaScreenFor(media)) {
                MediaScreen.Loading -> MediaLoading(
                    modifier = Modifier.fillMaxSize().padding(horizontal = gutter),
                )

                is MediaScreen.Unavailable -> EmptyState(
                    title = "Media unavailable",
                    body = screen.reason,
                    modifier = Modifier.align(Alignment.Center).padding(horizontal = gutter),
                )

                MediaScreen.NothingPlaying -> EmptyState(
                    title = "Nothing playing",
                    body = "Start music or a video on this PC and it shows up here.",
                    modifier = Modifier.align(Alignment.Center).padding(horizontal = gutter),
                )

                MediaScreen.Track -> {
                    if (media != null) {
                        MediaTrack(
                            media = media,
                            receivedAtMs = receivedAtMs,
                            ready = ready,
                            haptic = haptic,
                            onControl = onControl,
                            onInput = onInput,
                            loadArtwork = loadArtwork,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MediaLoading(modifier: Modifier = Modifier) {
    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        DeckSpinner(size = 20.dp)
        Spacer(modifier = Modifier.height(DeckSpacing.sm))
        Text(
            text = "Looking for media on this PC",
            style = MaterialTheme.typography.titleMedium,
            color = DeckMuted,
            textAlign = TextAlign.Center,
        )
    }
}
