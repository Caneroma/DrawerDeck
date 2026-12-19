package com.rijhan.deck.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.ui.components.DeckInset
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckMiniButton
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.deckTextFieldColors
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOnPrimary
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSheetScrim
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckSurfaceWell
import com.rijhan.deck.ui.theme.DeckText

private fun pageHint(page: PageConfig): String = when (page.type) {
    PageType.USAGE -> "Agent usage limits"
    PageType.MACROS -> "All macros"
    PageType.SYSTEM -> "PC metrics"
    PageType.TOUCHPAD -> "Pointer and gestures"
    PageType.KEYBOARD -> "Text, keys, shortcuts"
    PageType.MACRO_GROUP -> "Macros · ${page.group ?: "All groups"}"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PagesSheet(
    pages: List<PageConfig>,
    groups: List<String>,
    onPagesChange: (List<PageConfig>) -> Unit,
    onDismiss: () -> Unit,
    onForgetHost: (() -> Unit)? = null,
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
    var newTitle by remember { mutableStateOf("") }
    var selectedGroup by remember { mutableStateOf<String?>(null) }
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
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = DeckSpacing.screenGutter)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
        ) {
            Text(
                text = "Pages",
                style = MaterialTheme.typography.headlineMedium,
                color = DeckText,
            )
            Text(
                text = "Choose what appears in your tab bar and in what order. Layout stays on this phone.",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
            )

            Spacer(modifier = Modifier.height(DeckSpacing.xxs))

            val visibleCount = PageConfigOps.visible(draft).size
            DeckInset(
                modifier = Modifier.fillMaxWidth(),
                color = DeckSurfaceWell,
                contentPadding = PaddingValues(0.dp),
                verticalArrangement = Arrangement.spacedBy(0.dp),
            ) {
                draft.forEachIndexed { index, page ->
                    val isLastVisible = page.visible && visibleCount <= 1
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = DeckSpacing.lg, vertical = DeckSpacing.md),
                        verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.Top,
                            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                        ) {
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
                            ) {
                                Text(
                                    text = page.title,
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.SemiBold,
                                    ),
                                    color = DeckText,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = pageHint(page),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = DeckMuted,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (isLastVisible) {
                                    Text(
                                        text = "At least one page stays visible",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = DeckMuted,
                                        modifier = Modifier.padding(top = DeckSpacing.xxs),
                                    )
                                }
                            }
                            Switch(
                                checked = page.visible,
                                onCheckedChange = { checked ->
                                    val updated = PageConfigOps.setVisible(draft, page.id, checked)
                                    if (updated != draft) commit(updated)
                                },
                                enabled = !isLastVisible,
                                colors = SwitchDefaults.colors(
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
                                ),
                                modifier = Modifier.semantics {
                                    contentDescription = "Show ${page.title}"
                                },
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.End),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            DeckMiniButton(
                                text = "Up",
                                onClick = {
                                    commit(PageConfigOps.move(draft, page.id, -1))
                                },
                                enabled = index > 0,
                                modifier = Modifier.semantics {
                                    contentDescription = "Move ${page.title} up"
                                },
                            )
                            DeckMiniButton(
                                text = "Down",
                                onClick = {
                                    commit(PageConfigOps.move(draft, page.id, 1))
                                },
                                enabled = index < draft.lastIndex,
                                modifier = Modifier.semantics {
                                    contentDescription = "Move ${page.title} down"
                                },
                            )
                            if (page.type == PageType.MACRO_GROUP) {
                                DeckMiniButton(
                                    text = "Remove",
                                    onClick = {
                                        commit(PageConfigOps.remove(draft, page.id))
                                    },
                                    contentColor = DeckDanger,
                                    containerColor = DeckDanger.copy(alpha = 0.10f),
                                    borderColor = DeckDanger.copy(alpha = 0.30f),
                                    modifier = Modifier.semantics {
                                        contentDescription = "Remove ${page.title}"
                                    },
                                )
                            }
                        }
                    }
                    if (index < draft.lastIndex) {
                        HorizontalDivider(color = DeckHairline, thickness = 1.dp)
                    }
                }
            }

            HorizontalDivider(color = DeckHairline, thickness = 1.dp)
            Spacer(modifier = Modifier.height(DeckSpacing.xxs))

            Text(
                text = "Add macro page",
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = DeckText,
            )
            Text(
                text = "Create another page of macro buttons, optionally limited to one macro group.",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
            )
            OutlinedTextField(
                value = newTitle,
                onValueChange = { newTitle = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Page title") },
                placeholder = { Text("Optional") },
                singleLine = true,
                shape = DeckShapes.field,
                colors = deckTextFieldColors(),
                textStyle = MaterialTheme.typography.bodyMedium,
            )
            DeckMicroLabel(text = "Macro group")
            Column(modifier = Modifier.fillMaxWidth().selectableGroup()) {
                val options = listOf<String?>(null) + groups.map { it as String? }
                options.forEach { option ->
                    val selected = selectedGroup == option
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .selectable(
                                selected = selected,
                                role = Role.RadioButton,
                                onClick = { selectedGroup = option },
                            ),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                    ) {
                        RadioButton(
                            selected = selected,
                            onClick = null,
                            colors = RadioButtonDefaults.colors(
                                selectedColor = DeckPrimary,
                                unselectedColor = DeckMuted,
                            ),
                        )
                        Text(
                            text = option ?: "All macros",
                            style = MaterialTheme.typography.bodyMedium,
                            color = DeckText,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            DeckSecondaryButton(
                text = "Add page",
                onClick = {
                    val updated = PageConfigOps.addMacroPage(draft, newTitle, selectedGroup)
                    commit(updated)
                    newTitle = ""
                    selectedGroup = null
                },
                modifier = Modifier.fillMaxWidth(),
            )

            HorizontalDivider(color = DeckHairline, thickness = 1.dp)

            DeckQuietButton(
                text = "Reset pages",
                onClick = { showResetConfirm = true },
                contentColor = DeckMuted,
                modifier = Modifier.fillMaxWidth(),
            )

            if (onForgetHost != null) {
                DeckQuietButton(
                    text = "Forget this PC",
                    onClick = onForgetHost,
                    contentColor = DeckDanger,
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            DeckPrimaryButton(
                text = "Done",
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth(),
                minHeight = 52.dp,
            )
            Spacer(modifier = Modifier.height(DeckSpacing.lg))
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
                    text = "Reset pages?",
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                )
            },
            text = {
                Text(
                    text = "Restore the default page order and visibility? Custom macro pages will be removed.",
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
                    contentColor = DeckDanger,
                )
            },
            dismissButton = {
                DeckQuietButton(
                    text = "Cancel",
                    onClick = { showResetConfirm = false },
                    contentColor = DeckMuted,
                )
            },
        )
    }
}
