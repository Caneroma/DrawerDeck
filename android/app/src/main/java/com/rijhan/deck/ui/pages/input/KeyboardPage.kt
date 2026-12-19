package com.rijhan.deck.ui.pages.input

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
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
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning
import kotlin.math.roundToInt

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
    haptics: Boolean = true,
) {
    val ready = connection is ConnectionState.Ready
    val latestOnInput by rememberUpdatedState(onInput)
    val haptic = rememberHaptic(haptics)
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

    val entry: @Composable () -> Unit = {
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
    }

    val keys: @Composable () -> Unit = {
        KeyGroups(
            ready = ready,
            onInput = { event -> latestOnInput(event) },
            haptic = haptic,
        )
    }

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        if (maxWidth > maxHeight) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(
                        start = DeckSpacing.screenGutter,
                        end = DeckSpacing.screenGutter,
                        top = DeckSpacing.md,
                        bottom = DeckSpacing.xxl,
                    ),
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
            ) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
                ) {
                    entry()
                }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
                ) {
                    keys()
                }
            }
        } else {
            Column(
                modifier = Modifier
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
                entry()
                keys()
                Spacer(modifier = Modifier.height(DeckSpacing.sm))
            }
        }
    }
}

@Composable
private fun KeyGroups(
    ready: Boolean,
    onInput: (InputEvent) -> Unit,
    haptic: (HapticFeedbackType) -> Unit,
) {
    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val columns = keyGridColumns(maxWidth.value.roundToInt())
        Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap)) {
            SectionHeader("Media")
            KeyGrid(
                items = mediaKeys,
                columns = columns,
                enabled = ready,
                haptic = haptic,
                label = { media -> media.label },
                onPress = { media ->
                    if (ready) onInput(keyChordEvent(emptyList(), media.key))
                },
            )

            SectionHeader("Special keys")
            KeyGrid(
                items = specialKeys,
                columns = columns,
                enabled = ready,
                haptic = haptic,
                label = { (label, _) -> label },
                onPress = { (_, key) ->
                    if (ready) onInput(keyChordEvent(emptyList(), key))
                },
            )

            SectionHeader("Shortcuts")
            KeyGrid(
                items = commonShortcuts,
                columns = columns,
                enabled = ready,
                haptic = haptic,
                label = { shortcut -> shortcut.label },
                onPress = { shortcut ->
                    if (ready) onInput(keyChordEvent(shortcut.modifiers, shortcut.key))
                },
            )
        }
    }
}

@Composable
private fun <T> KeyGrid(
    items: List<T>,
    columns: Int,
    enabled: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    label: (T) -> String,
    onPress: (T) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        items.chunked(columns).forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
            ) {
                rowItems.forEach { item ->
                    DeckKey(
                        label = label(item),
                        enabled = enabled,
                        onClick = {
                            haptic(HapticFeedbackType.TextHandleMove)
                            onPress(item)
                        },
                        modifier = Modifier.weight(1f),
                    )
                }
                repeat(columns - rowItems.size) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}
