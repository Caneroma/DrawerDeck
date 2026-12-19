package com.rijhan.deck.ui.pages.input

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.KeyChord
import com.rijhan.deck.proto.Modifier as KeyModifier
import com.rijhan.deck.proto.TextInput
import com.rijhan.deck.ui.components.DeckInfoBanner
import com.rijhan.deck.ui.components.DeckKey
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.SectionHeader
import com.rijhan.deck.ui.components.deckTextFieldColors
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning

private val specialKeys: List<Pair<String, String>> = listOf(
    "Esc" to "escape",
    "Tab" to "tab",
    "Enter" to "enter",
    "Backspace" to "backspace",
    "Delete" to "delete",
    "Home" to "home",
    "End" to "end",
    "PgUp" to "page_up",
    "PgDn" to "page_down",
    "Up" to "up",
    "Down" to "down",
    "Left" to "left",
    "Right" to "right",
)

private fun keyChordEvent(modifiers: List<KeyModifier>, key: String): InputEvent =
    InputEvent.newBuilder()
        .setKeyChord(
            KeyChord.newBuilder()
                .addAllModifiers(modifiers)
                .setKey(key),
        )
        .build()

private fun textInputEvent(text: String): InputEvent =
    InputEvent.newBuilder()
        .setTextInput(TextInput.newBuilder().setText(text))
        .build()

@Composable
fun KeyboardPage(
    connection: ConnectionState,
    onInput: (InputEvent) -> Unit,
    modifier: Modifier = Modifier,
) {
    val ready = connection is ConnectionState.Ready
    val latestOnInput by rememberUpdatedState(onInput)
    var buffer by remember { mutableStateOf(TextFieldValue("")) }

    val sendBuffer: () -> Unit = {
        if (ready) {
            val text = sendTextAction(buffer.text)
            if (text != null) {
                latestOnInput(textInputEvent(text))
                buffer = TextFieldValue("")
            }
        }
    }

    val onBackspace: () -> Unit = {
        if (ready) {
            when (val action = backspaceAction(buffer.text)) {
                is BackspaceAction.EditBuffer -> {
                    buffer = TextFieldValue(
                        text = action.text,
                        selection = TextRange(action.text.length),
                    )
                }
                BackspaceAction.SendHostBackspace -> {
                    latestOnInput(keyChordEvent(emptyList(), "backspace"))
                }
            }
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.screenGutter,
                top = DeckSpacing.md,
                bottom = DeckSpacing.xxl,
            ),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
    ) {
        Text(
            text = "Keyboard",
            style = MaterialTheme.typography.titleLarge,
            color = DeckText,
            modifier = Modifier.padding(top = DeckSpacing.xxs),
        )

        OutlinedTextField(
            value = buffer,
            onValueChange = { buffer = it },
            modifier = Modifier.fillMaxWidth(),
            placeholder = { Text("Type here, then Send") },
            maxLines = 3,
            shape = DeckShapes.field,
            colors = deckTextFieldColors(),
            textStyle = MaterialTheme.typography.bodyLarge,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
            keyboardActions = KeyboardActions(onSend = { sendBuffer() }),
        )

        if (!ready) {
            DeckInfoBanner(
                text = "Connect to send input.",
                color = DeckWarning,
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            DeckPrimaryButton(
                text = "Send",
                onClick = sendBuffer,
                enabled = ready && buffer.text.isNotEmpty(),
                modifier = Modifier.weight(1f),
            )
            DeckSecondaryButton(
                text = "Backspace",
                onClick = onBackspace,
                enabled = ready,
                modifier = Modifier.weight(1f),
            )
        }

        SectionHeader("Special keys")
        Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
            specialKeys.chunked(3).forEach { rowKeys ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    rowKeys.forEach { (label, key) ->
                        DeckKey(
                            label = label,
                            enabled = ready,
                            onClick = {
                                if (ready) latestOnInput(keyChordEvent(emptyList(), key))
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    repeat(3 - rowKeys.size) {
                        Spacer(modifier = Modifier.weight(1f))
                    }
                }
            }
        }

        SectionHeader("Shortcuts")
        Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
            commonShortcuts.chunked(3).forEach { rowShortcuts ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    rowShortcuts.forEach { shortcut ->
                        DeckKey(
                            label = shortcut.label,
                            enabled = ready,
                            onClick = {
                                if (ready) {
                                    latestOnInput(
                                        keyChordEvent(shortcut.modifiers, shortcut.key),
                                    )
                                }
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    repeat(3 - rowShortcuts.size) {
                        Spacer(modifier = Modifier.weight(1f))
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(DeckSpacing.sm))
    }
}
