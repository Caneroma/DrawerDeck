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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.Role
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
            label = "Reconnecting"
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
            text = label,
            style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.2.sp),
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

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

/** Text-only quiet action with a soft tonal press wash; 48dp min touch target. */
@Composable
fun DeckQuietButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    contentColor: Color = DeckPrimary,
    minHeight: Dp = 48.dp,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedContainer by animateColorAsState(
        targetValue = if (enabled && pressed) DeckSurfaceRaised.copy(alpha = 0.75f) else Color.Transparent,
        animationSpec = tween(durationMillis = 100, easing = FastOutSlowInEasing),
        label = "quietButtonBackground",
    )
    val animatedContent by animateColorAsState(
        targetValue = if (enabled) contentColor else DeckFaintMuted,
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "quietButtonContent",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = minHeight)
            .pressScale(interaction, enabled)
            .clip(DeckShapes.key)
            .background(animatedContainer)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
            color = animatedContent,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Compact tonal control for sheet row actions (Up/Down/Remove). */
@Composable
fun DeckMiniButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    contentColor: Color = DeckText,
    containerColor: Color = DeckSurfaceRaised,
    borderColor: Color = DeckHairlineStrong,
    minHeight: Dp = 48.dp,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val animatedContainer by animateColorAsState(
        targetValue = when {
            !enabled -> Color.Transparent
            pressed -> lerp(containerColor, Color.White, 0.08f)
            else -> containerColor
        },
        animationSpec = tween(durationMillis = 110, easing = FastOutSlowInEasing),
        label = "miniButtonContainer",
    )
    val animatedContent by animateColorAsState(
        targetValue = if (enabled) contentColor else DeckFaintMuted,
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "miniButtonContent",
    )
    val animatedBorder by animateColorAsState(
        targetValue = if (enabled) borderColor else DeckHairline,
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "miniButtonBorder",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = minHeight)
            .pressScale(interaction, enabled)
            .clip(DeckShapes.key)
            .background(animatedContainer)
            .border(1.dp, animatedBorder, DeckShapes.key)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = FontWeight.Medium,
                letterSpacing = 0.2.sp,
            ),
            color = animatedContent,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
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

/** Small brand mark: three layered signal bars in a tonal rounded square. */
@Composable
fun DeckMark(
    modifier: Modifier = Modifier,
    size: Dp = 56.dp,
) {
    val shape = RoundedCornerShape(18.dp)
    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .background(DeckSurfaceRaised)
            .border(1.dp, DeckHairlineStrong, shape),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(26.dp)) {
            val barHeight = 3.5.dp.toPx()
            val radius = androidx.compose.ui.geometry.CornerRadius(barHeight / 2f)
            val w = this.size.width
            val h = this.size.height
            drawRoundRect(
                color = DeckPrimary,
                topLeft = Offset(0f, h * 0.16f),
                size = Size(w, barHeight),
                cornerRadius = radius,
            )
            drawRoundRect(
                color = DeckPrimary.copy(alpha = 0.72f),
                topLeft = Offset(0f, h * 0.43f),
                size = Size(w * 0.72f, barHeight),
                cornerRadius = radius,
            )
            drawRoundRect(
                color = DeckPrimary.copy(alpha = 0.45f),
                topLeft = Offset(0f, h * 0.70f),
                size = Size(w * 0.44f, barHeight),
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
    focusedLabelColor = DeckPrimary,
    unfocusedLabelColor = DeckMuted,
    disabledLabelColor = DeckFaintMuted,
    errorLabelColor = DeckDanger,
    focusedPlaceholderColor = DeckFaintMuted,
    unfocusedPlaceholderColor = DeckMuted,
    disabledPlaceholderColor = DeckFaintMuted,
    errorPlaceholderColor = DeckFaintMuted,
)
