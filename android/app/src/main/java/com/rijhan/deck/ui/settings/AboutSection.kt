package com.rijhan.deck.ui.settings

import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.update.UpdateUiState
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.shell.connectionSummary
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText

/**
 * ABOUT section of the settings sheet: the app version and the paired PC, both read only, and the
 * forget action that already exists on the home screen flow.
 */
@Composable
fun AboutSection(
    hostName: String,
    connection: ConnectionState,
    rttMs: Long?,
    onForgetHost: () -> Unit,
    update: UpdateUiState = UpdateUiState(),
    onCheckUpdates: () -> Unit = {},
    onOpenRelease: (String) -> Unit = {},
) {
    val context = LocalContext.current
    val version = remember(context) { installedVersionName(context) }

    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        SettingsGroup(title = "ABOUT") {
            ReadOnlyRow(
                label = "Version",
                value = aboutVersionText(version),
                valueStyle = DeckMonoNumeric,
            )
            SettingsDivider()
            UpdateRows(
                state = update,
                onCheck = onCheckUpdates,
                onGetUpdate = { update.available?.let { onOpenRelease(it.pageUrl) } },
            )
            SettingsDivider()
            ReadOnlyRow(
                label = "Paired PC",
                value = hostName,
                valueStyle = MaterialTheme.typography.bodyLarge,
            )
            SettingsDivider()
            ReadOnlyRow(
                label = "Connection",
                value = connectionSummary(connection, rttMs),
                valueStyle = MaterialTheme.typography.bodyLarge,
            )
        }
        DeckQuietButton(
            text = "Forget this PC",
            onClick = onForgetHost,
            tone = DeckButtonTone.Danger,
            compact = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun ReadOnlyRow(
    label: String,
    value: String,
    valueStyle: TextStyle,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = SettingsRowMinHeight)
            .padding(horizontal = DeckSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.titleMedium,
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = value,
            style = valueStyle,
            color = DeckMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Version name from the installed package, or an empty string when it cannot be read. */
private fun installedVersionName(context: Context): String = try {
    context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()
} catch (_: PackageManager.NameNotFoundException) {
    ""
}
