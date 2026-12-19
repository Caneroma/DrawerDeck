package com.rijhan.deck.ui.pages.system

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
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
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.layout.columnsFor
import com.rijhan.deck.ui.layout.rememberDeckLayout
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoHero
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText

private const val SpanUnits = 6
private const val SectionMinWidthDp = 340
private val SparklineHeightPortrait = 44.dp
private val SparklineHeightLandscape = 72.dp

@Composable
fun SystemPage(
    system: SystemSnapshot?,
    connection: ConnectionState,
    modifier: Modifier = Modifier,
) {
    val layout = rememberDeckLayout()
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

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val contentWidthDp = (maxWidth - DeckSpacing.screenGutter * 2).value.toInt()
        val columns = columnsFor(contentWidthDp, SectionMinWidthDp)
        val cardSpan = SpanUnits / columns

        LazyVerticalGrid(
            columns = GridCells.Fixed(SpanUnits),
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.screenGutter,
                top = DeckSpacing.md,
                bottom = DeckSpacing.xxl,
            ),
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.cardGap),
        ) {
            item(
                key = "system-header",
                span = { GridItemSpan(maxLineSpan) },
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = DeckSpacing.xxs),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "System",
                        style = MaterialTheme.typography.titleLarge,
                        color = DeckText,
                        modifier = Modifier.weight(1f),
                        maxLines = 1,
                    )
                }
            }

            if (system == null) {
                item(
                    key = "system-empty",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    EmptyState(
                        title = "Waiting for PC metrics",
                        body = "Live CPU, memory, network, and hardware readings " +
                            "appear while this page is open.",
                    )
                }
                if (connection !is ConnectionState.Ready) {
                    item(
                        key = "system-connection",
                        span = { GridItemSpan(maxLineSpan) },
                    ) {
                        Text(
                            text = "Waiting for the host connection to become ready.",
                            style = MaterialTheme.typography.bodySmall,
                            color = DeckMuted,
                            textAlign = TextAlign.Center,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = DeckSpacing.lg),
                        )
                    }
                }
            } else {
                val view = buildSections(system)
                val spanBySection = view.primary.map { it.section }
                    .zip(primarySpans(view.primary.map { it.section }, columns))
                    .toMap()

                items(
                    items = view.primary,
                    key = { "system-section-${it.section.name}" },
                    span = { model -> GridItemSpan((spanBySection[model.section] ?: 1) * cardSpan) },
                ) { model ->
                    if (model.section == HardwareSection.CPU) {
                        CpuCard(
                            model = model,
                            history = history.toList(),
                            hasTemperatureSensors = view.hasTemperatureSensors,
                            isLandscape = layout.isLandscape,
                        )
                    } else if (model.diskSpace != null) {
                        DiskSpaceCard(
                            diskSpace = model.diskSpace,
                            temperature = model.temperature,
                        )
                    } else {
                        SectionCard(
                            title = model.section.title(),
                            temperature = model.temperature,
                        ) {
                            model.headline?.let { SectionHeadlineBlock(it) }
                            SectionRowList(rows = model.rows)
                        }
                    }
                }

                if (view.other.isNotEmpty()) {
                    item(
                        key = "system-other",
                        span = { GridItemSpan(maxLineSpan) },
                    ) {
                        OtherSensorsCard(groups = view.other)
                    }
                }

                item(
                    key = "system-footer",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    Text(
                        text = view.footer.text,
                        style = MaterialTheme.typography.bodySmall,
                        color = DeckMuted,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = DeckSpacing.xs),
                    )
                }
            }
        }
    }
}

@Composable
private fun CpuCard(
    model: SectionModel,
    history: List<Float>,
    hasTemperatureSensors: Boolean,
    isLandscape: Boolean,
) {
    SectionCard(
        title = model.section.title(),
        temperature = model.temperature,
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
                modifier = Modifier.padding(bottom = 6.dp),
                maxLines = 1,
            )
        }
        CpuSparkline(
            history = history,
            modifier = Modifier
                .fillMaxWidth()
                .height(if (isLandscape) SparklineHeightLandscape else SparklineHeightPortrait),
        )
        if (!hasTemperatureSensors) {
            Text(
                text = "No temperature or fan sensors reported. " +
                    "Hardware sensors are optional on the host.",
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
