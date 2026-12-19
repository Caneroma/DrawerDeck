package com.rijhan.deck.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextFieldColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.WindowStatus
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMicroLabel
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOutline
import com.rijhan.deck.ui.theme.DeckOnPrimary
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckSurfaceWell
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning
import com.rijhan.deck.ui.theme.DeckAccentLabel
import java.util.Locale

/**
 * Tactile press feedback: responds on pointer-down with a short critically
 * damped scale (no bounce) and honors the system animator duration scale.
 */
@Composable
fun Modifier.pressScale(
    interactionSource: InteractionSource,
    enabled: Boolean = true,
    pressedScale: Float = 0.97f,
): Modifier {
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (enabled && pressed) pressedScale else 1f,
        animationSpec = tween(durationMillis = 90, easing = FastOutSlowInEasing),
        label = "pressScale",
    )
    return this.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

/** Shared tonal card surface; depth comes from tone plus a hairline highlight. */
@Composable
fun DeckCard(
    modifier: Modifier = Modifier,
    tone: Color = DeckSurface,
    contentPadding: PaddingValues = PaddingValues(DeckSpacing.xl),
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier,
        color = tone,
        shape = DeckShapes.card,
        border = BorderStroke(1.dp, DeckHairline),
    ) {
        Column(
            modifier = Modifier.padding(contentPadding),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
            content = content,
        )
    }
}

/** Recessed inset surface for lists, fields and output wells, separated by tone and a hairline highlight. */
@Composable
fun DeckInset(
    modifier: Modifier = Modifier,
    color: Color = DeckSurfaceWell,
    shape: Shape = DeckShapes.inset,
    contentPadding: PaddingValues = PaddingValues(DeckSpacing.lg),
    verticalArrangement: Arrangement.Vertical = Arrangement.spacedBy(DeckSpacing.sm),
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier,
        color = color,
        shape = shape,
        border = BorderStroke(1.dp, DeckHairline),
    ) {
        Column(
            modifier = Modifier.padding(contentPadding),
            verticalArrangement = verticalArrangement,
            content = content,
        )
    }
}

/** Tracked uppercase micro label used for eyebrows and group captions. */
@Composable
fun DeckMicroLabel(
    text: String,
    modifier: Modifier = Modifier,
    color: Color = DeckMuted,
) {
    Text(
        text = text.uppercase(Locale.US),
        style = DeckMicroLabel,
        color = color,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}

/** Quiet semantic inset strip with a thin accent bar; not another card. */
@Composable
fun DeckInfoBanner(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
    title: String? = null,
    supporting: String? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(DeckShapes.banner)
            .background(color.copy(alpha = 0.09f))
            .border(1.dp, color.copy(alpha = 0.18f), DeckShapes.banner)
            .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .padding(top = DeckSpacing.xxs)
                .width(3.dp)
                .height(if (title != null) 32.dp else 16.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(color),
        )
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
        ) {
            if (title != null) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = color,
                )
            }
            Text(
                text = text,
                style = if (title != null) MaterialTheme.typography.bodyMedium else MaterialTheme.typography.bodySmall,
                color = if (title != null) DeckText else color,
            )
            if (supporting != null) {
                Text(
                    text = supporting,
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                )
            }
        }
    }
}

/** Threshold color for a usage percentage; shared by meters and their labels. */
fun usageLevelColor(usedPercent: Double, status: WindowStatus): Color = when {
    status == WindowStatus.WINDOW_STATUS_LIMIT_REACHED || usedPercent >= 90.0 -> DeckDanger
    usedPercent >= 70.0 -> DeckWarning
    else -> DeckText
}

fun meterColor(usedPercent: Double, status: WindowStatus): Color = when {
    status == WindowStatus.WINDOW_STATUS_LIMIT_REACHED || usedPercent >= 90.0 -> DeckDanger
    usedPercent >= 70.0 -> DeckWarning
    status == WindowStatus.WINDOW_STATUS_UNKNOWN -> DeckMuted
    else -> DeckPrimary
}

/** Rounded usage meter; fills from the left with a calm width transition. */
@Composable
fun Meter(
    usedPercent: Double,
    status: WindowStatus = WindowStatus.WINDOW_STATUS_OK,
    modifier: Modifier = Modifier,
    colorOverride: Color? = null,
) {
    val fraction = if (usedPercent.isNaN()) {
        0f
    } else {
        (usedPercent.coerceIn(0.0, 100.0) / 100.0).toFloat()
    }
    val animatedFraction by animateFloatAsState(
        targetValue = fraction,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "meterFill",
    )
    val barColor = colorOverride ?: meterColor(usedPercent, status)
    Box(
        modifier = modifier
            .height(DeckSpacing.sm)
            .clip(RoundedCornerShape(4.dp))
            .background(DeckSurfaceRaised),
    ) {
        if (animatedFraction > 0f) {
            Box(
                modifier = Modifier
                    .fillMaxHeight()
                    .fillMaxWidth(animatedFraction)
                    .clip(RoundedCornerShape(4.dp))
                    .background(barColor),
            )
        }
    }
}

/** Quiet status marker: a small semantic dot followed by a readable label. */
@Composable
fun StatusBadge(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .size(7.dp)
                .clip(CircleShape)
                .background(color),
        )
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall.copy(
                fontWeight = FontWeight.Medium,
                letterSpacing = 0.2.sp,
            ),
            color = color,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Centered empty/loading state with a quiet accent marker. */
@Composable
fun EmptyState(
    title: String,
    body: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = DeckSpacing.xl, vertical = 44.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Box(
            modifier = Modifier
                .size(32.dp)
                .clip(DeckShapes.badge)
                .background(DeckSurfaceWell)
                .border(1.dp, DeckHairline, DeckShapes.badge),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(DeckPrimary.copy(alpha = 0.7f)),
            )
        }
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = DeckText,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = DeckSpacing.xs),
        )
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = DeckMuted,
            textAlign = TextAlign.Center,
        )
    }
}

/** Colored dot plus connection label, compact enough for a 360dp top bar. */
@Composable
fun ConnectionPill(
    state: ConnectionState,
    modifier: Modifier = Modifier,
    discovering: Boolean = false,
    shortLabel: String? = null,
) {
    val label: String
    val dotTarget: Color
    when (state) {
        ConnectionState.Disconnected -> {
            label = "Offline"
            dotTarget = DeckMuted
        }
        ConnectionState.Connecting -> {
            label = "Connecting"
            dotTarget = DeckWarning
        }
        ConnectionState.Pairing -> {
            label = "Pairing"
            dotTarget = DeckWarning
        }
        ConnectionState.AwaitingApproval -> {
            label = "Awaiting approval"
            dotTarget = DeckWarning
        }
        ConnectionState.Authenticating -> {
            label = "Signing in"
            dotTarget = DeckWarning
        }
        is ConnectionState.Ready -> {
            label = "Connected"
            dotTarget = DeckSuccess
        }
        is ConnectionState.Reconnecting -> {
            label = reconnectingLabel(discovering)
            dotTarget = DeckWarning
        }
        is ConnectionState.Failed -> {
            label = "Failed"
            dotTarget = DeckDanger
        }
    }
    val dotColor by animateColorAsState(
        targetValue = dotTarget,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "connectionDot",
    )
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .size(7.dp)
                .clip(CircleShape)
                .background(dotColor),
        )
        Text(
            text = shortLabel ?: label,
            style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.2.sp),
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Wording for the reconnecting state; names the search only while discovery runs. */
internal fun reconnectingLabel(discovering: Boolean): String =
    if (discovering) "Looking for this PC on your network" else "Reconnecting"

/** Section header row: tracked micro title with optional muted trailing text. */
@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    trailing: String? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(top = DeckSpacing.xs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Text(
            text = title.uppercase(Locale.US),
            style = DeckMicroLabel,
            color = DeckMuted,
            modifier = Modifier.weight(1f),
            maxLines = 1,
        )
        if (trailing != null) {
            Text(
                text = trailing,
                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.2.sp),
                color = DeckMuted,
                maxLines = 1,
            )
        }
    }
}

/** Primary filled action: 52dp min height, 16dp radius, instant press feedback. */
@Composable
fun DeckPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    minHeight: Dp = 52.dp,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedContainer by animateColorAsState(
        targetValue = when {
            !enabled -> DeckSurfaceRaised
            pressed -> lerp(DeckPrimary, Color.White, 0.14f)
            else -> DeckPrimary
        },
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "primaryButtonContainer",
    )
    val animatedContent by animateColorAsState(
        targetValue = if (enabled) DeckOnPrimary else DeckFaintMuted,
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "primaryButtonContent",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = minHeight)
            .pressScale(interaction, enabled)
            .clip(DeckShapes.control)
            .background(animatedContainer)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.xl, vertical = DeckSpacing.md),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
            color = animatedContent,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Secondary tonal action for alternate choices and cancellations. */
@Composable
fun DeckSecondaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    minHeight: Dp = 52.dp,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedContainer by animateColorAsState(
        targetValue = when {
            !enabled -> DeckSurfaceWell
            pressed -> DeckSurfaceHighest
            else -> DeckSurfaceRaised
        },
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "secondaryButtonContainer",
    )
    val animatedContent by animateColorAsState(
        targetValue = if (enabled) DeckText else DeckFaintMuted,
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "secondaryButtonContent",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = minHeight)
            .pressScale(interaction, enabled)
            .clip(DeckShapes.control)
            .background(animatedContainer)
            .border(1.dp, if (enabled) DeckHairlineStrong else DeckHairline, DeckShapes.control)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.xl, vertical = DeckSpacing.md),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
            color = animatedContent,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Tone of a low emphasis action: neutral cream, lime for the next step, red for removal. */
enum class DeckButtonTone { Neutral, Accent, Danger }

private fun DeckButtonTone.labelColor(): Color = when (this) {
    DeckButtonTone.Neutral -> DeckText
    DeckButtonTone.Accent -> DeckAccentLabel
    DeckButtonTone.Danger -> DeckDanger
}

private fun DeckButtonTone.outlineColor(): Color = when (this) {
    DeckButtonTone.Neutral -> DeckOutline
    DeckButtonTone.Accent -> DeckPrimary.copy(alpha = 0.55f)
    DeckButtonTone.Danger -> DeckDanger
}

/** Visible height of a low emphasis action. Compact sits inside cards and sheet rows. */
private fun deckActionHeight(compact: Boolean): Dp = if (compact) 36.dp else 44.dp

/**
 * Paints the 12dp keycap-style fill and 1dp outline, vertically centred inside the
 * modifier's bounds. The bounds can be taller than the visible shape so the touch
 * target stays at 48dp while the drawn control stays at 44dp or 36dp.
 */
private fun Modifier.deckActionChrome(fill: Color, outline: Color, compact: Boolean): Modifier =
    drawBehind {
        val visual = deckActionHeight(compact).toPx()
        val top = ((size.height - visual) / 2f).coerceAtLeast(0f)
        val outlined = DeckShapes.key.createOutline(Size(size.width, visual), layoutDirection, this)
        val path = Path().apply {
            when (outlined) {
                is Outline.Rectangle -> addRect(outlined.rect)
                is Outline.Rounded -> addRoundRect(outlined.roundRect)
                is Outline.Generic -> addPath(outlined.path)
            }
        }
        translate(top = top) {
            drawPath(path = path, color = fill)
            drawPath(path = path, color = outline, style = Stroke(width = 1.dp.toPx()))
        }
    }

/**
 * Visible but low emphasis action. It is not a filled primary button: it has a raised
 * fill, a 1dp outline, a label, and presses to [DeckSurfaceHighest] with the usual scale.
 */
@Composable
private fun DeckLowEmphasisAction(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier,
    enabled: Boolean,
    compact: Boolean,
    minWidth: Dp,
    minHeight: Dp,
    labelStyle: TextStyle,
    labelColor: Color,
    fillColor: Color,
    outlineColor: Color,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedFill by animateColorAsState(
        targetValue = if (enabled && pressed) DeckSurfaceHighest else fillColor,
        animationSpec = tween(durationMillis = 100, easing = FastOutSlowInEasing),
        label = "lowEmphasisFill",
    )
    val animatedLabel by animateColorAsState(
        targetValue = if (enabled) labelColor else labelColor.copy(alpha = 0.45f),
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "lowEmphasisLabel",
    )
    val animatedOutline by animateColorAsState(
        targetValue = if (enabled) outlineColor else outlineColor.copy(alpha = outlineColor.alpha * 0.5f),
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "lowEmphasisOutline",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = minWidth, minHeight = minHeight)
            .pressScale(interaction, enabled)
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .deckActionChrome(fill = animatedFill, outline = animatedOutline, compact = compact)
            .padding(horizontal = DeckSpacing.md),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = labelStyle,
            color = animatedLabel,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Default label style for low emphasis actions: labelLarge, medium weight. */
@Composable
private fun deckActionLabelStyle(): TextStyle =
    MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium)

/**
 * Text action with a raised fill and 1dp outline. [tone] picks the label and outline colour.
 * [compact] gives the 36dp visible height used inside cards. The touch target is at least
 * [minHeight] tall and [minWidth] wide.
 */
@Composable
fun DeckQuietButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tone: DeckButtonTone = DeckButtonTone.Neutral,
    compact: Boolean = false,
    contentColor: Color? = null,
    minHeight: Dp = 48.dp,
    minWidth: Dp = 48.dp,
    labelStyle: TextStyle? = null,
) {
    DeckLowEmphasisAction(
        text = text,
        onClick = onClick,
        modifier = modifier,
        enabled = enabled,
        compact = compact,
        minWidth = minWidth,
        minHeight = minHeight,
        labelStyle = labelStyle ?: deckActionLabelStyle(),
        labelColor = contentColor ?: tone.labelColor(),
        fillColor = DeckSurfaceRaised,
        outlineColor = tone.outlineColor(),
    )
}

/** Compact low emphasis action for sheet row actions (Up, Down, Remove). Same look as [DeckQuietButton]. */
@Composable
fun DeckMiniButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tone: DeckButtonTone = DeckButtonTone.Neutral,
    compact: Boolean = false,
    contentColor: Color? = null,
    containerColor: Color? = null,
    borderColor: Color? = null,
    minHeight: Dp = 48.dp,
) {
    DeckLowEmphasisAction(
        text = text,
        onClick = onClick,
        modifier = modifier,
        enabled = enabled,
        compact = compact,
        minWidth = 48.dp,
        minHeight = minHeight,
        labelStyle = deckActionLabelStyle(),
        labelColor = contentColor ?: tone.labelColor(),
        fillColor = containerColor ?: DeckSurfaceRaised,
        outlineColor = borderColor ?: tone.outlineColor(),
    )
}

/**
 * Non-interactive pill with the quiet action look. Use it inside a row that is already the
 * tap target, so the row keeps a single button for accessibility.
 */
@Composable
fun DeckActionPill(
    text: String,
    modifier: Modifier = Modifier,
    tone: DeckButtonTone = DeckButtonTone.Neutral,
    compact: Boolean = true,
) {
    Box(
        modifier = modifier
            .defaultMinSize(minHeight = deckActionHeight(compact))
            .deckActionChrome(fill = DeckSurfaceRaised, outline = tone.outlineColor(), compact = compact)
            .padding(horizontal = DeckSpacing.md),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = deckActionLabelStyle(),
            color = tone.labelColor(),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private const val DeckIconDisabledAlpha = 0.45f

/**
 * Icon-only low emphasis action in the header gear style: a 40dp circle (36dp when [compact])
 * with a raised fill and 1dp outline, inside a 48dp touch target. The icon takes the label
 * colour of [tone]. [contentDescription] is what assistive tech reads, and [stateDescription]
 * says why the button is unavailable. [iconModifier] lets the caller animate the glyph.
 */
@Composable
fun DeckIconButton(
    icon: Painter,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tone: DeckButtonTone = DeckButtonTone.Neutral,
    compact: Boolean = false,
    stateDescription: String? = null,
    iconModifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedFill by animateColorAsState(
        targetValue = if (enabled && pressed) DeckSurfaceHighest else DeckSurfaceRaised,
        animationSpec = tween(durationMillis = 100, easing = FastOutSlowInEasing),
        label = "iconButtonFill",
    )
    val label = contentDescription
    val state = stateDescription
    Box(
        modifier = modifier
            .size(48.dp)
            .semantics {
                this.contentDescription = label
                if (state != null) this.stateDescription = state
                role = Role.Button
            }
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(if (compact) 36.dp else 40.dp)
                .alpha(if (enabled) 1f else DeckIconDisabledAlpha)
                .pressScale(interaction, enabled)
                .clip(CircleShape)
                .background(animatedFill, CircleShape)
                .border(1.dp, tone.outlineColor(), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painter = icon,
                contentDescription = null,
                tint = tone.labelColor(),
                modifier = Modifier
                    .size(22.dp)
                    .then(iconModifier),
            )
        }
    }
}

/** Tactile keycap: tonal surface, 12dp radius, top-edge highlight, press scale. */
@Composable
fun DeckKey(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    minHeight: Dp = 48.dp,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedContainer by animateColorAsState(
        targetValue = when {
            !enabled -> DeckSurfaceWell
            pressed -> DeckSurfaceHighest
            else -> DeckSurfaceRaised
        },
        animationSpec = tween(durationMillis = 90, easing = FastOutSlowInEasing),
        label = "keyContainer",
    )
    val animatedContent by animateColorAsState(
        targetValue = if (enabled) DeckText else DeckFaintMuted,
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "keyContent",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = minHeight)
            .pressScale(interaction, enabled)
            .clip(DeckShapes.key)
            .background(animatedContainer)
            .border(1.dp, if (enabled) DeckHairlineStrong else DeckHairline, DeckShapes.key)
            .drawBehind {
                val inset = 12.dp.toPx().coerceAtMost(size.width / 4f)
                val topY = 1.dp.toPx()
                drawLine(
                    color = if (enabled) DeckHairlineStrong else DeckHairline,
                    start = Offset(inset, topY),
                    end = Offset(size.width - inset, topY),
                    strokeWidth = 1.dp.toPx(),
                )
                val bottomY = size.height - 1.dp.toPx()
                drawLine(
                    color = Color.Black.copy(alpha = 0.28f),
                    start = Offset(inset, bottomY),
                    end = Offset(size.width - inset, bottomY),
                    strokeWidth = 1.dp.toPx(),
                )
            }
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.xs, vertical = DeckSpacing.sm),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = FontWeight.Medium,
                letterSpacing = 0.1.sp,
            ),
            color = animatedContent,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
        )
    }
}

/** Brand mark: a 2 by 2 grid of keys with the top-right key in the accent. */
@Composable
fun DeckMark(
    modifier: Modifier = Modifier,
    size: Dp = 56.dp,
) {
    Canvas(modifier = modifier.size(size)) {
        // Mark geometry lives in a 108 unit space: 28 unit keys, 6 unit gap,
        // 8 unit corner radius, starting at 23 units on each axis.
        val unit = this.size.width / 108f
        val keySize = Size(28f * unit, 28f * unit)
        val radius = androidx.compose.ui.geometry.CornerRadius(8f * unit)
        val keys = listOf(
            Offset(23f, 23f) to DeckText,
            Offset(57f, 23f) to DeckPrimary,
            Offset(23f, 57f) to DeckText,
            Offset(57f, 57f) to DeckText,
        )
        keys.forEach { (origin, color) ->
            drawRoundRect(
                color = color,
                topLeft = Offset(origin.x * unit, origin.y * unit),
                size = keySize,
                cornerRadius = radius,
            )
        }
    }
}

/** Small inline progress ring matching the accent system. */
@Composable
fun DeckSpinner(
    modifier: Modifier = Modifier,
    color: Color = DeckPrimary,
    size: Dp = 16.dp,
) {
    CircularProgressIndicator(
        modifier = modifier.size(size),
        strokeWidth = 2.dp,
        color = color,
    )
}

/** Shared styled text field palette for OutlinedTextField call sites. */
@Composable
fun deckTextFieldColors(): TextFieldColors = OutlinedTextFieldDefaults.colors(
    focusedTextColor = DeckText,
    unfocusedTextColor = DeckText,
    disabledTextColor = DeckMuted,
    errorTextColor = DeckText,
    focusedContainerColor = DeckSurfaceWell,
    unfocusedContainerColor = DeckSurfaceWell,
    disabledContainerColor = DeckSurfaceWell,
    errorContainerColor = DeckSurfaceWell,
    cursorColor = DeckPrimary,
    errorCursorColor = DeckDanger,
    focusedBorderColor = DeckPrimary,
    unfocusedBorderColor = DeckHairlineStrong,
    disabledBorderColor = DeckHairline,
    errorBorderColor = DeckDanger,
    focusedLabelColor = DeckAccentLabel,
    unfocusedLabelColor = DeckMuted,
    disabledLabelColor = DeckFaintMuted,
    errorLabelColor = DeckDanger,
    focusedPlaceholderColor = DeckFaintMuted,
    unfocusedPlaceholderColor = DeckMuted,
    disabledPlaceholderColor = DeckFaintMuted,
    errorPlaceholderColor = DeckFaintMuted,
)
