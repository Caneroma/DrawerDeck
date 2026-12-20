package com.rijhan.deck.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.update.UpdateUiState
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText

/**
 * The update rows inside the ABOUT group: the check button, one result line, and when a newer
 * release is known, the release notes (collapsed by default) and the button that opens its page.
 */
@Composable
fun UpdateRows(
    state: UpdateUiState,
    onCheck: () -> Unit,
    onGetUpdate: () -> Unit,
) {
    var notesOpen by rememberSaveable { mutableStateOf(false) }
    val release = state.available
    val resultLine = updateResultLine(state)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        DeckSecondaryButton(
            text = UpdateCopy.CHECK_FOR_UPDATES,
            onClick = onCheck,
            enabled = !state.checking,
            minHeight = 48.dp,
            modifier = Modifier.fillMaxWidth(),
        )
        if (resultLine != null) {
            Text(
                text = resultLine,
                style = MaterialTheme.typography.bodyMedium,
                color = DeckText,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        if (release != null) {
            DeckPrimaryButton(
                text = UpdateCopy.GET_UPDATE,
                onClick = onGetUpdate,
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                text = UpdateCopy.RELEASE_HINT,
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
            )
            DeckQuietButton(
                text = if (notesOpen) UpdateCopy.HIDE_NOTES else UpdateCopy.SHOW_NOTES,
                onClick = { notesOpen = !notesOpen },
                compact = true,
                modifier = Modifier.fillMaxWidth(),
            )
            if (notesOpen) {
                Text(
                    text = release.notes.ifEmpty { UpdateCopy.NO_NOTES },
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                )
            }
        }
    }
}
