package com.rijhan.deck.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchColors
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.settings.DEFAULT_POINTER_SPEED
import com.rijhan.deck.core.settings.InputSettings
import com.rijhan.deck.core.settings.MAX_POINTER_SPEED
import com.rijhan.deck.core.settings.MIN_POINTER_SPEED
import com.rijhan.deck.core.settings.formatPointerSpeed
import com.rijhan.deck.core.settings.snapPointerSpeed
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOnPrimary
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckSurfaceWell
import com.rijhan.deck.ui.theme.DeckText

/** Primary-coloured switch styling shared by the settings sheet sections. */
@Composable
fun deckSwitchColors(): SwitchColors = SwitchDefaults.colors(
    checkedThumbColor = DeckOnPrimary,
    checkedTrackColor = DeckPrimary,
    checkedBorderColor = DeckPrimary,
    uncheckedThumbColor = DeckMuted,
    uncheckedTrackColor = DeckSurfaceRaised,
    uncheckedBorderColor = DeckHairlineStrong,
    disabledCheckedThumbColor = DeckMuted,
    disabledCheckedTrackColor = DeckPrimary.copy(alpha = 0.35f),
    disabledCheckedBorderColor = DeckPrimary.copy(alpha = 0.25f),
    disabledUncheckedThumbColor = DeckFaintMuted,
    disabledUncheckedTrackColor = DeckSurfaceWell,
    disabledUncheckedBorderColor = DeckHairline,
)

/**
 * CONTROLS section of the settings sheet. [settings] is the sheet's draft;
 * every change is reported through [onChange], which persists it.
 */
@Composable
fun ControlsSection(
    settings: InputSettings,
    onChange: (InputSettings) -> Unit,
) {
    // Local drag position. It is re-keyed only when the draft speed changes,
    // which happens after a drag ends and the snapped value is committed.
    var speed by remember(settings.pointerSpeed) {
        mutableFloatStateOf(settings.pointerSpeed.takeIf { it.isFinite() } ?: DEFAULT_POINTER_SPEED)
    }

    SettingsGroup(title = "CONTROLS") {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = SettingsRowMinHeight),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Mouse pointer speed",
                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = DeckText,
                )
                Text(
                    text = formatPointerSpeed(speed),
                    style = DeckMonoNumeric,
                    color = DeckMuted,
                )
            }
            Slider(
                value = speed,
                onValueChange = { speed = it },
                onValueChangeFinished = {
                    onChange(settings.copy(pointerSpeed = snapPointerSpeed(speed)))
                },
                valueRange = MIN_POINTER_SPEED..MAX_POINTER_SPEED,
                steps = 19,
                colors = SliderDefaults.colors(
                    thumbColor = DeckText,
                    activeTrackColor = DeckPrimary,
                    inactiveTrackColor = DeckSurfaceHighest,
                ),
                modifier = Modifier.semantics {
                    contentDescription = "Mouse pointer speed"
                    stateDescription = formatPointerSpeed(speed)
                },
            )
        }
        SettingsDivider()
        SettingSwitchRow(
            title = "Natural scroll",
            caption = "Content follows your fingers",
            checked = settings.naturalScroll,
            onCheckedChange = { onChange(settings.copy(naturalScroll = it)) },
        )
        SettingsDivider()
        SettingSwitchRow(
            title = "Haptic feedback",
            caption = "A short tick on key, macro and drag presses",
            checked = settings.haptics,
            onCheckedChange = { onChange(settings.copy(haptics = it)) },
        )
        SettingsDivider()
        SettingSwitchRow(
            title = "Keep screen on while the app is open",
            caption = "The phone stays awake while this app is in front",
            checked = settings.keepScreenOn,
            onCheckedChange = { onChange(settings.copy(keepScreenOn = it)) },
        )
    }
}

@Composable
private fun SettingSwitchRow(
    title: String,
    caption: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = SettingsRowMinHeight)
            .toggleable(value = checked, role = Role.Switch, onValueChange = onCheckedChange)
            .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
    ) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = DeckText,
            )
            Text(
                text = caption,
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
            )
        }
        Switch(
            checked = checked,
            onCheckedChange = null,
            colors = deckSwitchColors(),
        )
    }
}
