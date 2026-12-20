package com.rijhan.deck.ui.shell

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckAccentLabel
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.toFiniteSpec
import com.rijhan.deck.ui.theme.DeckMono
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary

/** Where the selected line sits: the top edge in the bottom bar, the start edge in the rail. */
internal enum class IndicatorEdge { TOP, START }

private val IndicatorThickness = 2.dp
internal val TabLabelSlotHeight = 12.dp

internal val TabLabelStyle = TextStyle(
    fontFamily = DeckMono,
    fontWeight = FontWeight.Medium,
    fontSize = 10.sp,
    lineHeight = 12.sp,
    letterSpacing = 0.3.sp,
)

/**
 * One item of the bottom bar or the rail. The icon is drawn by [icon] with the tint for the
 * selection state. A selected item draws its [title] under the icon when [labelled] is true.
 * [description] is what TalkBack reads.
 */
@Composable
internal fun NavItem(
    title: String,
    description: String,
    selected: Boolean,
    edge: IndicatorEdge,
    onClick: () -> Unit,
    modifier: Modifier,
    labelled: Boolean = true,
    icon: @Composable (tint: Color) -> Unit,
) {
    val interaction = remember(title) { MutableInteractionSource() }
    val tint by animateColorAsState(
        targetValue = if (selected) DeckAccentLabel else DeckMuted,
        animationSpec = DeckMotion.fade.toFiniteSpec(),
        label = "navTint",
    )
    Box(
        modifier = modifier
            .drawBehind {
                if (selected) {
                    when (edge) {
                        IndicatorEdge.TOP -> drawRect(DeckPrimary, size = Size(size.width, IndicatorThickness.toPx()))
                        IndicatorEdge.START -> drawRect(DeckPrimary, size = Size(IndicatorThickness.toPx(), size.height))
                    }
                }
            }
            .pressScale(interaction)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .selectable(
                selected = selected,
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Tab,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        BoxWithConstraints(
            modifier = Modifier.fillMaxSize(),
            contentAlignment = Alignment.Center,
        ) {
            val fontScale = LocalDensity.current.fontScale
            val slotWidthDp = maxWidth.value
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                icon(tint)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(TabLabelSlotHeight),
                    contentAlignment = Alignment.Center,
                ) {
                    val fit = tabLabelFor(title, selected, labelled, slotWidthDp, fontScale)
                    if (fit != null) {
                        Text(
                            text = fit.text,
                            style = TabLabelStyle.copy(
                                fontSize = fit.sizeSp.sp,
                                letterSpacing = fit.trackingSp.sp,
                            ),
                            color = DeckAccentLabel,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}
