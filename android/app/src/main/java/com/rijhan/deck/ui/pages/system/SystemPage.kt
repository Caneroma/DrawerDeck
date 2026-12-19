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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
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
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.Meter
import com.rijhan.deck.ui.components.SectionHeader
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import kotlin.math.roundToInt

@Composable
fun SystemPage(
    system: SystemSnapshot?,
    connection: ConnectionState,
    modifier: Modifier = Modifier,
) {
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

    LazyColumn(
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "system-header") {
            val subtitle = if (system != null) {
                listOf(system.hostname.trim(), system.osName.trim())
                    .filter { it.isNotEmpty() }
                    .joinToString(" · ")
            } else {
                ""
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "System",
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                    modifier = Modifier.weight(1f),
                )
                if (subtitle.isNotEmpty()) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        if (system == null) {
            item(key = "system-empty") {
                EmptyState(
                    title = "Waiting for PC metrics",
                    body = "Live CPU, memory, network, and hardware readings " +
                        "appear while this page is open.",
                )
            }
            if (connection !is ConnectionState.Ready) {
                item(key = "system-connection") {
                    Text(
                        text = "Waiting for the host connection to become ready.",
                        style = MaterialTheme.typography.bodySmall,
                        color = DeckMuted,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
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

            item(key = "system-tiles") {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        HeadlineTile(
                            title = "CPU",
                            value = "${cpuPercent.roundToInt()}%",
                            caption = "Load",
                            modifier = Modifier.weight(1f),
                        )
                        HeadlineTile(
                            title = "Memory",
                            value = SystemFormat.bytesGiB(system.memoryUsedBytes),
                            caption = "of ${SystemFormat.bytesGiB(system.memoryTotalBytes)} · " +
                                "${SystemFormat.memoryPercent(system.memoryUsedBytes, system.memoryTotalBytes)}%",
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        if (gpuUsage != null) {
                            HeadlineTile(
                                title = "GPU",
                                value = "${gpuUsage.roundToInt()}%",
                                caption = "Load",
                                modifier = Modifier.weight(1f),
                            )
                        } else if (gpuTemp != null) {
                            HeadlineTile(
                                title = "GPU",
                                value = SystemFormat.sensorValue(gpuTemp),
                                caption = "Temp",
                                modifier = Modifier.weight(1f),
                            )
                        } else {
                            HeadlineTile(
                                title = "GPU",
                                value = "—",
                                caption = "No GPU sensor",
                                modifier = Modifier.weight(1f),
                            )
                        }
                        HeadlineTile(
                            title = "CPU temp",
                            value = if (cpuTemp != null) SystemFormat.sensorValue(cpuTemp) else "—",
                            caption = if (cpuTemp != null) "Temperature" else "No sensor",
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }

            item(key = "system-sparkline") {
                DeckCard(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = "CPU load · last 60 samples",
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckMuted,
                    )
                    CpuSparkline(
                        history = history.toList(),
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(56.dp),
                    )
                }
            }

            item(key = "system-network") {
                DeckCard(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = "Network",
                        style = MaterialTheme.typography.titleMedium,
                        color = DeckText,
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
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

            item(key = "system-hardware-header") {
                SectionHeader(
                    title = "Hardware",
                    trailing = "${sensors.size} ${if (sensors.size == 1) "sensor" else "sensors"}",
                )
            }

            if (sensors.isEmpty()) {
                item(key = "system-hardware-empty") {
                    DeckCard(modifier = Modifier.fillMaxWidth()) {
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
                ) { entry ->
                    HardwareGroupCard(group = entry.key, sensors = entry.value)
                }
            }

            if (disks.isNotEmpty()) {
                item(key = "system-storage-header") {
                    SectionHeader(
                        title = "Storage",
                        trailing = "${disks.size} ${if (disks.size == 1) "volume" else "volumes"}",
                    )
                }
                itemsIndexed(
                    items = disks,
                    key = { index, disk -> "disk-${disk.mount}-$index" },
                ) { _, disk ->
                    val percent = SystemFormat.memoryPercent(disk.usedBytes, disk.totalBytes)
                    DeckCard(modifier = Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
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

            item(key = "system-footer") {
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
                        .padding(top = 4.dp),
                )
            }
        }
    }
}

@Composable
private fun HeadlineTile(
    title: String,
    value: String,
    caption: String,
    modifier: Modifier = Modifier,
) {
    DeckCard(modifier = modifier) {
        Text(
            text = title.uppercase(),
            style = MaterialTheme.typography.labelSmall,
            letterSpacing = 0.8.sp,
            color = DeckMuted,
            maxLines = 1,
        )
        Text(
            text = value,
            style = DeckMonoNumeric.copy(fontSize = 22.sp, lineHeight = 26.sp),
            color = DeckText,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = caption,
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
            maxLines = 1,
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
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = DeckMuted,
        )
        Text(
            text = value,
            style = DeckMonoNumeric.copy(fontSize = 16.sp, lineHeight = 22.sp),
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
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
            color = DeckSurfaceRaised,
            start = Offset(0f, baselineY),
            end = Offset(size.width, baselineY),
            strokeWidth = 1f,
        )
        if (history.isEmpty()) return@Canvas
        val pad = 2.dp.toPx()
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

        val path = Path()
        val lastIndex = history.size - 1
        for (index in history.indices) {
            val x = pad + usableWidth * index / lastIndex
            val y = yFor(history[index])
            if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        drawPath(
            path = path,
            color = DeckPrimary,
            style = Stroke(
                width = 2.dp.toPx(),
                cap = StrokeCap.Round,
                join = StrokeJoin.Round,
            ),
        )
    }
}

@Composable
private fun HardwareGroupCard(
    group: String,
    sensors: List<HardwareSensor>,
) {
    DeckCard(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = group,
            style = MaterialTheme.typography.labelSmall,
            color = DeckMuted,
        )
        sensors.forEach { sensor ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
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
                )
            }
        }
    }
}
