package com.rijhan.deck.ui.pages.system

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.proto.PowerAction
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.ui.components.CardSlot
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.EqualHeightCardColumn
import com.rijhan.deck.ui.components.StateCopy
import com.rijhan.deck.ui.layout.SYSTEM_SECTION_MIN_DP
import com.rijhan.deck.ui.layout.cardGridColumns
import com.rijhan.deck.ui.layout.rememberDeckLayout
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoHero
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText

private val SparklineHeightPortrait = 40.dp
private val SparklineHeightLandscape = 64.dp

@Composable
fun SystemPage(
    system: SystemSnapshot?,
    connection: ConnectionState,
    pairedHost: PairedHost? = null,
    onPower: (PowerAction) -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val layout = rememberDeckLayout()
    val powerState = powerSectionState(pairedHost, connection is ConnectionState.Ready)
    val history = remember { mutableStateListOf<Float>() }
    LaunchedEffect(system?.timestampMs) {
        system?.let { snapshot ->
            val cpu = if (snapshot.cpuUsagePercent.isFinite()) {
                snapshot.cpuUsagePercent.coerceIn(0.0, 100.0).toFloat()
            } else {
                0f
            }
            history.add(cpu)
            while (history.size > 60) {
                history.removeAt(0)
            }
        }
    }

    val columns = cardGridColumns(layout, SYSTEM_SECTION_MIN_DP)
    val slots: List<CardSlot> = when {
        system == null -> buildList {
            add(CardSlot(columns) { EmptyState(state = StateCopy.systemWaiting) })
            if (connection !is ConnectionState.Ready) {
                add(
                    CardSlot(columns) {
                        Text(
                            text = StateCopy.systemWaitingForPc,
                            style = MaterialTheme.typography.bodySmall,
                            color = DeckMuted,
                            textAlign = TextAlign.Center,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = DeckSpacing.lg),
                        )
                    },
                )
            }
            if (powerState.visible) {
                add(
                    CardSlot(columns) { cardModifier ->
                        PowerSection(
                            state = powerState,
                            onAction = onPower,
                            modifier = cardModifier,
                        )
                    },
                )
            }
        }
        else -> buildList {
            val view = buildSections(system)
            val spans = primarySpans(view.primary.map { it.section }, columns)
            view.primary.forEachIndexed { index, model ->
                add(
                    CardSlot(spans[index]) { cardModifier ->
                        if (model.section == HardwareSection.CPU) {
                            CpuCard(
                                model = model,
                                history = history.toList(),
                                hasTemperatureSensors = view.hasTemperatureSensors,
                                isLandscape = layout.isLandscape,
                                modifier = cardModifier,
                            )
                        } else if (model.diskSpace != null) {
                            DiskSpaceCard(
                                diskSpace = model.diskSpace,
                                temperature = model.temperature,
                                modifier = cardModifier,
                            )
                        } else {
                            SectionCard(
                                title = model.section.title(),
                                temperature = model.temperature,
                                modifier = cardModifier,
                            ) {
                                model.headline?.let { SectionHeadlineBlock(it) }
                                SectionRowList(rows = model.rows)
                            }
                        }
                    },
                )
            }
            if (view.other.isNotEmpty()) {
                add(
                    CardSlot(columns) { cardModifier ->
                        OtherSensorsCard(groups = view.other, modifier = cardModifier)
                    },
                )
            }
            if (powerState.visible) {
                add(
                    CardSlot(columns) { cardModifier ->
                        PowerSection(
                            state = powerState,
                            onAction = onPower,
                            modifier = cardModifier,
                        )
                    },
                )
            }
            add(
                CardSlot(columns) {
                    Text(
                        text = view.footer.text,
                        style = MaterialTheme.typography.bodySmall,
                        color = DeckMuted,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = DeckSpacing.xs),
                    )
                },
            )
        }
    }

    EqualHeightCardColumn(
        slots = slots,
        columns = columns,
        gap = DeckSpacing.cardGap,
        contentPadding = PaddingValues(
            start = DeckSpacing.screenGutter,
            end = DeckSpacing.screenGutter,
            top = DeckSpacing.sm,
            bottom = DeckSpacing.xxl,
        ),
        modifier = modifier.fillMaxSize(),
    )
}

@Composable
private fun CpuCard(
    model: SectionModel,
    history: List<Float>,
    hasTemperatureSensors: Boolean,
    isLandscape: Boolean,
    modifier: Modifier = Modifier,
) {
    SectionCard(
        title = model.section.title(),
        temperature = model.temperature,
        modifier = modifier,
    ) {
        // The value and its sparkline form one group, so the card spacing separates the group
        // from the header and the sparkline follows the value with a fixed gap.
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
            ) {
                Text(
                    text = model.headline?.value ?: "—",
                    style = DeckMonoHero,
                    color = DeckText,
                    maxLines = 1,
                    softWrap = false,
                )
                Text(
                    text = "Load, last 60 samples",
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                    modifier = Modifier.padding(bottom = DeckSpacing.xs),
                )
            }
            CpuSparkline(
                history = history,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(if (isLandscape) SparklineHeightLandscape else SparklineHeightPortrait),
            )
        }
        if (!hasTemperatureSensors) {
            Text(
                text = "No temperature or fan sensors reported. " +
                    "Hardware sensors are optional on the PC.",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
            )
        }
    }
}

@Composable
private fun CpuSparkline(
    history: List<Float>,
    modifier: Modifier = Modifier,
) {
    Canvas(modifier = modifier) {
        val baselineY = size.height - 1f
        drawLine(
            color = DeckHairlineStrong,
            start = Offset(0f, baselineY),
            end = Offset(size.width, baselineY),
            strokeWidth = 1f,
        )
        if (history.isEmpty()) return@Canvas
        val pad = 3.dp.toPx()
        val usableWidth = (size.width - pad * 2).coerceAtLeast(1f)
        val usableHeight = (size.height - pad * 2).coerceAtLeast(1f)
        fun yFor(value: Float): Float =
            size.height - pad - (value.coerceIn(0f, 100f) / 100f) * usableHeight

        if (history.size == 1) {
            drawCircle(
                color = DeckPrimary,
                radius = 2.5.dp.toPx(),
                center = Offset(size.width - pad, yFor(history[0])),
            )
            return@Canvas
        }

        val points = List(history.size) { index ->
            val x = pad + usableWidth * index / (history.size - 1)
            Offset(x, yFor(history[index]))
        }
        val path = Path()
        path.moveTo(points.first().x, points.first().y)
        for (index in 1 until points.size - 1) {
            val control = points[index]
            val next = points[index + 1]
            val mid = Offset((control.x + next.x) / 2f, (control.y + next.y) / 2f)
            path.quadraticTo(control.x, control.y, mid.x, mid.y)
        }
        val last = points.last()
        path.lineTo(last.x, last.y)
        drawPath(
            path = path,
            color = DeckPrimary,
            style = Stroke(
                width = 2.dp.toPx(),
                cap = StrokeCap.Round,
                join = StrokeJoin.Round,
            ),
        )
        drawCircle(
            color = DeckPrimary,
            radius = 2.5.dp.toPx(),
            center = last,
        )
    }
}
