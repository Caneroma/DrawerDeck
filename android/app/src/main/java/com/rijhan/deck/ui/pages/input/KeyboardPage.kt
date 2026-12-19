package com.rijhan.deck.ui.pages.input

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.KeyChord
import com.rijhan.deck.proto.Modifier as KeyModifier
import com.rijhan.deck.proto.TextInput
import com.rijhan.deck.ui.components.SectionHeader
import com.rijhan.deck.ui.theme.DeckMuted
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
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        OutlinedTextField(
            value = buffer,
            onValueChange = { buffer = it },
            modifier = Modifier.fillMaxWidth(),
            placeholder = { Text("Type here, then Send") },
            maxLines = 3,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
            keyboardActions = KeyboardActions(onSend = { sendBuffer() }),
        )

        if (!ready) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                color = DeckWarning.copy(alpha = 0.14f),
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, DeckWarning.copy(alpha = 0.4f)),
            ) {
                Text(
                    text = "Connect to send input.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = DeckWarning,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                onClick = sendBuffer,
                enabled = ready && buffer.text.isNotEmpty(),
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 52.dp),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
            ) {
                Text("Send", maxLines = 1)
            }
            OutlinedButton(
                onClick = onBackspace,
                enabled = ready,
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 52.dp),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
            ) {
                Text("Backspace", maxLines = 1)
            }
        }

        SectionHeader("Special keys")
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            specialKeys.chunked(4).forEach { rowKeys ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    rowKeys.forEach { (label, key) ->
                        OutlinedButton(
                            onClick = {
                                if (ready) latestOnInput(keyChordEvent(emptyList(), key))
                            },
                            enabled = ready,
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 48.dp),
                            contentPadding = PaddingValues(horizontal = 4.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (ready) DeckText else DeckMuted,
                                maxLines = 1,
                                softWrap = false,
                                overflow = TextOverflow.Clip,
                            )
                        }
                    }
                    repeat(4 - rowKeys.size) {
                        Spacer(modifier = Modifier.weight(1f))
                    }
                }
            }
        }

        SectionHeader("Shortcuts")
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            commonShortcuts.chunked(3).forEach { rowShortcuts ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    rowShortcuts.forEach { shortcut ->
                        OutlinedButton(
                            onClick = {
                                if (ready) {
                                    latestOnInput(
                                        keyChordEvent(shortcut.modifiers, shortcut.key),
                                    )
                                }
                            },
                            enabled = ready,
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 48.dp),
                            contentPadding = PaddingValues(horizontal = 4.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = shortcut.label,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (ready) DeckText else DeckMuted,
                                maxLines = 1,
                                softWrap = false,
                                overflow = TextOverflow.Clip,
                            )
                        }
                    }
                    repeat(3 - rowShortcuts.size) {
                        Spacer(modifier = Modifier.weight(1f))
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(24.dp))
    }
}
