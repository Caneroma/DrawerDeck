package com.rijhan.deck.ui.settings

import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.settings.InputSettings
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.shell.shortStatusLabel
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSheetScrim
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText

/** Settings sheets are capped at this width so landscape phones keep a readable column. */
private val SheetMaxWidth = 560.dp

/**
 * The one settings sheet. Sections, top to bottom: PAGES, CONTROLS, the theme
 * slot, THIS PC, then the footer. [pages] and [settings] are the drafts this
 * sheet edits; each change is reported immediately through the commit callbacks.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsSheet(
    pages: List<PageConfig>,
    hostName: String,
    connection: ConnectionState,
    onPagesChange: (List<PageConfig>) -> Unit,
    onDismiss: () -> Unit,
    onForgetHost: () -> Unit,
    settings: InputSettings = InputSettings(),
    onSettingsChange: (InputSettings) -> Unit = {},
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    // Local draft makes rapid reorder/toggle actions immediate. It is not
    // re-keyed on incoming flow updates while the sheet is open, so async
    // DataStore writes cannot overwrite newer edits with stale state.
    var draft by remember { mutableStateOf(pages) }
    val commit: (List<PageConfig>) -> Unit = { updated ->
        if (updated != draft) {
            draft = updated
            onPagesChange(updated)
        }
    }
    var settingsDraft by remember { mutableStateOf(settings) }
    val commitSettings: (InputSettings) -> Unit = { updated ->
        if (updated != settingsDraft) {
            settingsDraft = updated
            onSettingsChange(updated)
        }
    }
    var showResetConfirm by remember { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        shape = DeckShapes.sheet,
        containerColor = DeckSurface,
        contentColor = DeckText,
        tonalElevation = 0.dp,
        scrimColor = DeckSheetScrim,
        dragHandle = {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = DeckSpacing.md, bottom = DeckSpacing.sm),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .width(36.dp)
                        .height(4.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(DeckHairlineStrong),
                )
            }
        },
    ) {
        Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
            Column(
                modifier = Modifier
                    .widthIn(max = SheetMaxWidth)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = DeckSpacing.screenGutter)
                    .navigationBarsPadding(),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.lg),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs)) {
                    Text(
                        text = "Settings",
                        style = MaterialTheme.typography.headlineMedium,
                        color = DeckText,
                    )
                    Text(
                        text = "$hostName · ${shortStatusLabel(connection)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = DeckMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                PagesSection(
                    pages = draft,
                    haptics = settingsDraft.haptics,
                    onOrderChange = commit,
                    onVisibleChange = { id, visible ->
                        commit(PageConfigOps.setVisible(draft, id, visible))
                    },
                    onResetLayout = { showResetConfirm = true },
                )

                ControlsSection(
                    settings = settingsDraft,
                    onChange = commitSettings,
                )

                AppearanceSection()

                ThisPcSection(
                    hostName = hostName,
                    onForgetHost = onForgetHost,
                )

                HorizontalDivider(color = DeckHairline, thickness = 1.dp)
                SettingsFooter()
                Spacer(modifier = Modifier.height(DeckSpacing.lg))
            }
        }
    }

    if (showResetConfirm) {
        AlertDialog(
            onDismissRequest = { showResetConfirm = false },
            shape = DeckShapes.dialog,
            containerColor = DeckSurfaceRaised,
            tonalElevation = 0.dp,
            titleContentColor = DeckText,
            textContentColor = DeckMuted,
            title = {
                Text(
                    text = "Reset layout?",
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                )
            },
            text = {
                Text(
                    text = "Restore the default page order and visibility?",
                    style = MaterialTheme.typography.bodyMedium,
                    color = DeckMuted,
                )
            },
            confirmButton = {
                DeckQuietButton(
                    text = "Reset",
                    onClick = {
                        commit(PageConfigOps.defaults())
                        showResetConfirm = false
                    },
                    tone = DeckButtonTone.Danger,
                )
            },
            dismissButton = {
                DeckQuietButton(
                    text = "Cancel",
                    onClick = { showResetConfirm = false },
                    compact = true,
                )
            },
        )
    }
}

/**
 * Appearance section slot. The colour theme picker is added here in a later
 * task; until then this renders nothing.
 */
@Composable
private fun AppearanceSection() {
}

/** THIS PC section: the paired PC name and the forget action, which confirms in the home screen. */
@Composable
private fun ThisPcSection(
    hostName: String,
    onForgetHost: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        DeckMicroLabel(text = "THIS PC")
        Text(
            text = hostName,
            style = MaterialTheme.typography.titleMedium,
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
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
private fun SettingsFooter() {
    val context = LocalContext.current
    val version = remember(context) { versionName(context) }
    Text(
        text = if (version.isBlank()) "Deck" else "Deck $version",
        style = DeckMonoSmall,
        color = DeckMuted,
        modifier = Modifier.fillMaxWidth(),
        maxLines = 1,
    )
}

/** Version name from the installed package, or an empty string when it cannot be read. */
private fun versionName(context: Context): String = try {
    context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()
} catch (_: PackageManager.NameNotFoundException) {
    ""
}
