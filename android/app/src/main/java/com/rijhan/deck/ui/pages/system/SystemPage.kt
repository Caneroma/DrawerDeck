package com.rijhan.deck.ui.pages.system

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.HardwareSensor
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.proto.WindowStatus
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.DeckInset
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.Meter
import com.rijhan.deck.ui.components.SectionHeader
import com.rijhan.deck.ui.layout.columnsFor
import com.rijhan.deck.ui.layout.rememberDeckLayout
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoHero
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import kotlin.math.roundToInt

private const val SpanUnits = 6
private const val TileMinWidthDp = 150
private const val ListMinWidthDp = 320
private val TileMinHeight = 120.dp
private val HeroMaxHeightLandscape = 200.dp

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
        val tileSpan = SpanUnits / columnsFor(contentWidthDp, TileMinWidthDp)
        val listSpan = SpanUnits / columnsFor(contentWidthDp, ListMinWidthDp)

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
                val sensors = system.sensorsList
                val disks = system.disksList
                val cpuPercent = if (system.cpuUsagePercent.isFinite()) {
                    system.cpuUsagePercent.coerceIn(0.0, 100.0)
                } else {
                    0.0
                }
                val gpuUsage = system.gpuUsagePercent.takeIf {
                    system.hasGpuUsagePercent() && it.isFinite()
                }
                val gpuTemp = SystemFormat.primaryGpuTemp(sensors)
                val cpuTemp = SystemFormat.primaryCpuTemp(sensors)

                item(
                    key = "system-cpu",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    DeckCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .then(
                                if (layout.isLandscape) {
                                    Modifier.heightIn(max = HeroMaxHeightLandscape)
                                } else {
                                    Modifier
                                },
                            ),
                        contentPadding = PaddingValues(DeckSpacing.xl),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                        ) {
                            DeckMicroLabel(
                                text = "CPU",
                                color = DeckPrimary,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = "CPU load · last 60 samples",
                                style = MaterialTheme.typography.labelSmall,
                                color = DeckMuted,
                                maxLines = 1,
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.Bottom,
                            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                        ) {
                            Text(
                                text = "${cpuPercent.roundToInt()}%",
                                style = DeckMonoHero,
                                color = DeckText,
                                maxLines = 1,
                                softWrap = false,
                            )
                            Text(
                                text = "Load",
                                style = MaterialTheme.typography.bodySmall,
                                color = DeckMuted,
                                modifier = Modifier.padding(bottom = 6.dp),
                                maxLines = 1,
                            )
                        }
                        CpuSparkline(
                            history = history.toList(),
                            modifier = if (layout.isLandscape) {
                                Modifier.fillMaxWidth().weight(1f)
                            } else {
                                Modifier.fillMaxWidth().height(62.dp)
                            },
                        )
                    }
                }

                item(
                    key = "system-memory",
                    span = { GridItemSpan(tileSpan) },
                ) {
                    SecondaryTile(
                        title = "Memory",
                        value = SystemFormat.bytesGiB(system.memoryUsedBytes),
                        caption = "of ${SystemFormat.bytesGiB(system.memoryTotalBytes)} · " +
                            "${SystemFormat.memoryPercent(system.memoryUsedBytes, system.memoryTotalBytes)}%",
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                item(
                    key = "system-gpu",
                    span = { GridItemSpan(tileSpan) },
                ) {
                    val gpuValue: String
                    val gpuCaption: String
                    if (gpuUsage != null) {
                        gpuValue = "${gpuUsage.roundToInt()}%"
                        gpuCaption = "Load"
                    } else if (gpuTemp != null) {
                        gpuValue = SystemFormat.sensorValue(gpuTemp)
                        gpuCaption = "Temp"
                    } else {
                        gpuValue = "—"
                        gpuCaption = "No GPU sensor"
                    }
                    SecondaryTile(
                        title = "GPU",
                        value = gpuValue,
                        caption = gpuCaption,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                item(
                    key = "system-cpu-temp",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    DeckCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = TileMinHeight),
                        contentPadding = PaddingValues(
                            horizontal = DeckSpacing.xl,
                            vertical = DeckSpacing.lg,
                        ),
                    ) {
                        DeckMicroLabel(text = "CPU temp")
                        Text(
                            text = if (cpuTemp != null) SystemFormat.sensorValue(cpuTemp) else "—",
                            style = DeckMonoNumeric,
                            color = DeckText,
                            maxLines = 1,
                            softWrap = false,
                        )
                        Text(
                            text = if (cpuTemp != null) "Temperature" else "No sensor",
                            style = MaterialTheme.typography.bodySmall,
                            color = DeckMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                item(
                    key = "system-network",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    DeckInset(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = TileMinHeight),
                    ) {
                        DeckMicroLabel(text = "Network")
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                        ) {
                            NetworkColumn(
                                label = "Down",
                                value = SystemFormat.rate(system.netRxBytesPerSec),
                                modifier = Modifier.weight(1f),
                            )
                            NetworkColumn(
                                label = "Up",
                                value = SystemFormat.rate(system.netTxBytesPerSec),
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }

                item(
                    key = "system-hardware-header",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    SectionHeader(
                        title = "Hardware",
                        trailing = "${sensors.size} ${if (sensors.size == 1) "sensor" else "sensors"}",
                    )
                }

                if (sensors.isEmpty()) {
                    item(
                        key = "system-hardware-empty",
                        span = { GridItemSpan(maxLineSpan) },
                    ) {
                        DeckInset(modifier = Modifier.fillMaxWidth()) {
                            Text(
                                text = "No temperature or fan sensors reported. " +
                                    "Hardware sensors are optional on the host.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = DeckMuted,
                            )
                        }
                    }
                } else {
                    val grouped = sensors.groupBy { it.group.ifBlank { "Sensors" } }
                    items(
                        items = grouped.entries.toList(),
                        key = { "hw-group-${it.key}" },
                        span = { GridItemSpan(listSpan) },
                    ) { entry ->
                        HardwareGroupCard(group = entry.key, sensors = entry.value)
                    }
                }

                if (disks.isNotEmpty()) {
                    item(
                        key = "system-storage-header",
                        span = { GridItemSpan(maxLineSpan) },
                    ) {
                        SectionHeader(
                            title = "Storage",
                            trailing = "${disks.size} ${if (disks.size == 1) "volume" else "volumes"}",
                        )
                    }
                    itemsIndexed(
                        items = disks,
                        key = { index, disk -> "disk-${disk.mount}-$index" },
                        span = { _, _ -> GridItemSpan(listSpan) },
                    ) { _, disk ->
                        val percent = SystemFormat.memoryPercent(disk.usedBytes, disk.totalBytes)
                        DeckInset(modifier = Modifier.fillMaxWidth()) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Text(
                                    text = disk.mount.ifBlank { "Disk" },
                                    style = DeckMonoSmall,
                                    color = DeckText,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                Text(
                                    text = "${SystemFormat.bytesGiB(disk.usedBytes)} / " +
                                        SystemFormat.bytesGiB(disk.totalBytes),
                                    style = DeckMonoSmall,
                                    color = DeckMuted,
                                    maxLines = 1,
                                )
                            }
                            Meter(
                                usedPercent = percent.toDouble(),
                                status = WindowStatus.WINDOW_STATUS_OK,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }

                item(
                    key = "system-footer",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    val footer = listOfNotNull(
                        system.hostname.trim().takeIf { it.isNotEmpty() },
                        system.osName.trim().takeIf { it.isNotEmpty() },
                        "up ${SystemFormat.uptime(system.uptimeSecs)}",
                    ).joinToString(" · ")
                    Text(
                        text = footer,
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
private fun SecondaryTile(
    title: String,
    value: String,
    caption: String,
    modifier: Modifier = Modifier,
) {
    DeckCard(
        modifier = modifier.heightIn(min = TileMinHeight),
        contentPadding = PaddingValues(DeckSpacing.lg),
    ) {
        DeckMicroLabel(text = title)
        Text(
            text = value,
            style = DeckMonoNumeric,
            color = DeckText,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = caption,
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun NetworkColumn(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = DeckMuted,
        )
        Text(
            text = value,
            style = DeckMonoNumeric.copy(fontSize = 14.sp, lineHeight = 20.sp),
            color = DeckText,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Clip,
        )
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

@Composable
private fun HardwareGroupCard(
    group: String,
    sensors: List<HardwareSensor>,
) {
    DeckInset(
        modifier = Modifier.fillMaxWidth(),
        contentPadding = PaddingValues(
            horizontal = DeckSpacing.lg,
            vertical = DeckSpacing.md,
        ),
        verticalArrangement = Arrangement.spacedBy(0.dp),
    ) {
        DeckMicroLabel(
            text = group,
            modifier = Modifier.padding(bottom = DeckSpacing.xs),
        )
        sensors.forEachIndexed { index, sensor ->
            if (index > 0) {
                HorizontalDivider(color = DeckHairline, thickness = 1.dp)
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 42.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
            ) {
                Text(
                    text = sensor.label.ifBlank { sensor.id.ifBlank { "Sensor" } },
                    style = MaterialTheme.typography.bodyMedium,
                    color = DeckText,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = SystemFormat.sensorValue(sensor),
                    style = DeckMonoSmall,
                    color = DeckText,
                    maxLines = 1,
                    textAlign = TextAlign.End,
                )
            }
        }
    }
}
