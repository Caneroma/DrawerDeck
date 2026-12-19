package com.rijhan.deck.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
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
        containerColor = DeckSurface,
        contentColor = DeckText,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 8.dp)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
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

            Spacer(modifier = Modifier.height(2.dp))

            val visibleCount = PageConfigOps.visible(draft).size
            draft.forEachIndexed { index, page ->
                val isLastVisible = page.visible && visibleCount <= 1
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    color = DeckSurfaceRaised,
                    shape = RoundedCornerShape(14.dp),
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.Top,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = page.title,
                                    style = MaterialTheme.typography.titleMedium,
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
                            }
                            Switch(
                                checked = page.visible,
                                onCheckedChange = { checked ->
                                    val updated = PageConfigOps.setVisible(draft, page.id, checked)
                                    if (updated != draft) commit(updated)
                                },
                                enabled = !isLastVisible,
                                modifier = Modifier.semantics {
                                    contentDescription = "Show ${page.title}"
                                },
                            )
                        }
                        if (isLastVisible) {
                            Text(
                                text = "At least one page stays visible",
                                style = MaterialTheme.typography.bodySmall,
                                color = DeckMuted,
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            TextButton(
                                onClick = {
                                    commit(PageConfigOps.move(draft, page.id, -1))
                                },
                                enabled = index > 0,
                                modifier = Modifier
                                    .heightIn(min = 48.dp)
                                    .semantics {
                                        contentDescription = "Move ${page.title} up"
                                    },
                            ) {
                                Text("Up")
                            }
                            TextButton(
                                onClick = {
                                    commit(PageConfigOps.move(draft, page.id, 1))
                                },
                                enabled = index < draft.lastIndex,
                                modifier = Modifier
                                    .heightIn(min = 48.dp)
                                    .semantics {
                                        contentDescription = "Move ${page.title} down"
                                    },
                            ) {
                                Text("Down")
                            }
                            if (page.type == PageType.MACRO_GROUP) {
                                TextButton(
                                    onClick = {
                                        commit(PageConfigOps.remove(draft, page.id))
                                    },
                                    modifier = Modifier
                                        .heightIn(min = 48.dp)
                                        .semantics {
                                            contentDescription = "Remove ${page.title}"
                                        },
                                ) {
                                    Text("Remove", color = DeckDanger)
                                }
                            }
                        }
                    }
                }
            }

            HorizontalDivider(color = DeckSurfaceRaised, thickness = 1.dp)
            Spacer(modifier = Modifier.height(2.dp))

            Text(
                text = "Add macro page",
                style = MaterialTheme.typography.titleMedium,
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
                label = { Text("Page title (optional)") },
                placeholder = { Text("Page title (optional)") },
                singleLine = true,
            )
            Text(
                text = "Macro group",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
            )
            Column(modifier = Modifier.fillMaxWidth()) {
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
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        RadioButton(
                            selected = selected,
                            onClick = null,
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
            Button(
                onClick = {
                    val updated = PageConfigOps.addMacroPage(draft, newTitle, selectedGroup)
                    commit(updated)
                    newTitle = ""
                    selectedGroup = null
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp),
            ) {
                Text("Add page")
            }

            HorizontalDivider(color = DeckSurfaceRaised, thickness = 1.dp)

            OutlinedButton(
                onClick = { showResetConfirm = true },
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp),
            ) {
                Text("Reset pages")
            }

            if (onForgetHost != null) {
                TextButton(
                    onClick = onForgetHost,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp),
                ) {
                    Text("Forget this PC", color = DeckDanger)
                }
            }

            Button(
                onClick = onDismiss,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 52.dp),
            ) {
                Text("Done")
            }
            Spacer(modifier = Modifier.height(24.dp))
        }
    }

    if (showResetConfirm) {
        AlertDialog(
            onDismissRequest = { showResetConfirm = false },
            title = { Text("Reset pages?") },
            text = {
                Text("Restore the default page order and visibility? Custom macro pages will be removed.")
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        commit(PageConfigOps.defaults())
                        showResetConfirm = false
                    },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Reset", color = DeckDanger)
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showResetConfirm = false },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Cancel")
                }
            },
        )
    }
}
