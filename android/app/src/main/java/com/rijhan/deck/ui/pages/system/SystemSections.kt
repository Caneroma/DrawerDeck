package com.rijhan.deck.ui.pages.system

import com.rijhan.deck.proto.HardwareSensor
import com.rijhan.deck.proto.SensorKind
import com.rijhan.deck.proto.SystemSnapshot
import java.util.Locale
import kotlin.math.roundToInt

/** Hardware group a sensor or disk is shown under. The declaration order is the display order. */
enum class HardwareSection { CPU, GPU, MEMORY, STORAGE, NETWORK, COOLING, BOARD_AND_POWER }

enum class TempLevel { NORMAL, WARM, HOT }

/** Where a row's value comes from, so each sensor and disk can be traced to exactly one row. */
sealed interface RowSource {
    data class Sensor(val id: String) : RowSource
    data class Disk(val index: Int) : RowSource
    data object Derived : RowSource
}

data class SectionHeadline(
    val value: String,
    val caption: String,
    val usedPercent: Double? = null,
)

/** The primary temperature shown in a section header. */
data class SectionTemperature(
    val sensorId: String,
    val value: String,
    val level: TempLevel,
)

data class SectionRow(
    val label: String,
    val value: String,
    val source: RowSource,
    val usedPercent: Double? = null,
    val level: TempLevel? = null,
)

data class SectionModel(
    val section: HardwareSection,
    val headline: SectionHeadline?,
    val temperature: SectionTemperature?,
    val rows: List<SectionRow>,
) {
    val hasContent: Boolean
        get() = headline != null || temperature != null || rows.isNotEmpty()
}

/** Secondary sensors of one hardware group, shown inside the collapsed Other card. */
data class OtherGroup(val section: HardwareSection, val rows: List<SectionRow>)

data class HostFooter(val text: String)

data class SystemView(
    val primary: List<SectionModel>,
    val other: List<OtherGroup>,
    val footer: HostFooter,
    val hasTemperatureSensors: Boolean,
) {
    val otherSensorCount: Int
        get() = other.sumOf { it.rows.size }
}

private const val WarmTemperatureC = 70.0
private const val HotTemperatureC = 85.0
private const val CpuFullWidthBelowSections = 3

private val GpuKeywords = listOf(
    "gpu", "nvidia", "geforce", "radeon", "amdgpu", "rtx", "gtx", "quadro", "arc a",
)
private val CpuKeywords = listOf(
    "cpu", "core #", "core i", "ryzen", "package", "tctl", "tdie", "tccd", "ccd", "processor", "xeon",
)
private val MemoryKeywords = listOf("ram", "dimm", "dram", "memory")
private val StorageKeywords = listOf("nvme", "ssd", "hdd", "drive", "storage", "composite", "disk")
private val NetworkKeywords = listOf("wi-fi", "wifi", "wlan", "iwlwifi", "ethernet", "network", "nic")

/** Label keywords that mark the package-level CPU temperature, in preference order. */
private val CpuPrimaryKeywords = listOf("package", "tctl", "tdie")

private val HeaderTemperatureSections = setOf(
    HardwareSection.CPU,
    HardwareSection.GPU,
    HardwareSection.STORAGE,
)

/**
 * Hardware section for one sensor, from the lower-cased "group label" text. Fans are placed by
 * the CPU or GPU word first, and anything unmatched lands in board and power.
 */
fun classifySensor(sensor: HardwareSensor): HardwareSection {
    val text = "${sensor.group} ${sensor.label}".lowercase(Locale.US)
    if (sensor.kind == SensorKind.SENSOR_KIND_FAN_RPM) {
        return when {
            text.contains("cpu") -> HardwareSection.CPU
            text.contains("gpu") -> HardwareSection.GPU
            else -> HardwareSection.COOLING
        }
    }
    return when {
        text.containsAny(GpuKeywords) -> HardwareSection.GPU
        text.containsAny(CpuKeywords) -> HardwareSection.CPU
        text.containsAny(MemoryKeywords) -> HardwareSection.MEMORY
        text.containsAny(StorageKeywords) -> HardwareSection.STORAGE
        text.containsAny(NetworkKeywords) -> HardwareSection.NETWORK
        else -> HardwareSection.BOARD_AND_POWER
    }
}

/**
 * Temperature colour band. Below 70 C is normal, 70 up to 85 C is warm and 85 C or more is hot.
 * NaN, infinite and negative readings are not real temperatures and count as normal.
 */
fun temperatureLevel(celsius: Double): TempLevel = when {
    !celsius.isFinite() || celsius < 0.0 -> TempLevel.NORMAL
    celsius >= HotTemperatureC -> TempLevel.HOT
    celsius >= WarmTemperatureC -> TempLevel.WARM
    else -> TempLevel.NORMAL
}

/**
 * Index into [sensors] of the temperature that a section header shows, or null when the section
 * has no finite temperature. CPU prefers a package, Tctl or Tdie label; otherwise the hottest
 * finite temperature of the section wins, and the first one wins a tie.
 */
fun primaryTemperatureIndex(
    section: HardwareSection,
    sensors: List<HardwareSensor>,
    sectionOf: List<HardwareSection> = sensors.map(::classifySensor),
): Int? {
    val candidates = sensors.indices.filter { index ->
        val sensor = sensors[index]
        sectionOf[index] == section &&
            sensor.kind == SensorKind.SENSOR_KIND_TEMPERATURE_C &&
            sensor.value.isFinite()
    }
    if (section == HardwareSection.CPU) {
        for (keyword in CpuPrimaryKeywords) {
            candidates.firstOrNull { sensors[it].label.lowercase(Locale.US).contains(keyword) }
                ?.let { return it }
        }
    }
    return candidates.maxByOrNull { sensors[it].value }
}

/** The CPU card spans the full width in landscape only when there are fewer than three sections. */
fun cpuSpansFullWidth(isLandscape: Boolean, primaryCount: Int): Boolean =
    isLandscape && primaryCount < CpuFullWidthBelowSections

fun buildFooter(hostname: String, osName: String, uptimeSecs: Long): HostFooter {
    val parts = listOfNotNull(
        hostname.trim().takeIf { it.isNotEmpty() },
        osName.trim().takeIf { it.isNotEmpty() },
        "Up ${SystemFormat.uptime(uptimeSecs)}",
    )
    return HostFooter(parts.joinToString(" · "))
}

/**
 * Splits a snapshot into the essential cards and the secondary sensors. Every sensor and disk
 * appears exactly once across [SystemView.primary] and [SystemView.other].
 */
fun buildSections(snapshot: SystemSnapshot): SystemView {
    val sensors = snapshot.sensorsList
    val sectionOf = sensors.map(::classifySensor)
    val headerIndex: Map<HardwareSection, Int?> = HeaderTemperatureSections.associateWith { section ->
        primaryTemperatureIndex(section, sensors, sectionOf)
    }
    val consumed = headerIndex.values.filterNotNull().toSet()
    fun header(section: HardwareSection): SectionTemperature? =
        headerIndex[section]?.let { temperatureSummary(sensors[it]) }

    val primary = listOf(
        cpuSection(snapshot, header(HardwareSection.CPU)),
        gpuSection(snapshot, header(HardwareSection.GPU)),
        memorySection(snapshot),
        storageSection(snapshot, header(HardwareSection.STORAGE)),
        networkSection(snapshot),
    ).filter { it.hasContent }

    val other = HardwareSection.entries.mapNotNull { section ->
        val rows = sensors.indices
            .filter { it !in consumed && sectionOf[it] == section }
            .sortedBy { kindRank(sensors[it].kind) }
            .map { sensorRow(sensors[it]) }
        if (rows.isEmpty()) null else OtherGroup(section, rows)
    }

    return SystemView(
        primary = primary,
        other = other,
        footer = buildFooter(snapshot.hostname, snapshot.osName, snapshot.uptimeSecs),
        hasTemperatureSensors = sensors.any { it.kind == SensorKind.SENSOR_KIND_TEMPERATURE_C },
    )
}

private fun cpuSection(snapshot: SystemSnapshot, temperature: SectionTemperature?): SectionModel =
    SectionModel(
        section = HardwareSection.CPU,
        headline = SectionHeadline(value = "${cpuPercent(snapshot).roundToInt()}%", caption = "Load"),
        temperature = temperature,
        rows = emptyList(),
    )

private fun gpuSection(snapshot: SystemSnapshot, temperature: SectionTemperature?): SectionModel {
    val load = snapshot.gpuUsagePercent
        .takeIf { snapshot.hasGpuUsagePercent() && it.isFinite() }
        ?.coerceIn(0.0, 100.0)
    val rows = buildList {
        if (snapshot.hasGpuMemoryUsedBytes() &&
            snapshot.hasGpuMemoryTotalBytes() &&
            snapshot.gpuMemoryTotalBytes > 0L
        ) {
            val used = snapshot.gpuMemoryUsedBytes
            val total = snapshot.gpuMemoryTotalBytes
            add(
                SectionRow(
                    label = "VRAM",
                    value = usedOfTotal(used, total),
                    source = RowSource.Derived,
                    usedPercent = SystemFormat.memoryPercent(used, total).toDouble(),
                ),
            )
        }
    }
    return SectionModel(
        section = HardwareSection.GPU,
        headline = load?.let { SectionHeadline("${it.roundToInt()}%", "Load", it) },
        temperature = temperature,
        rows = rows,
    )
}

private fun memorySection(snapshot: SystemSnapshot): SectionModel {
    val total = snapshot.memoryTotalBytes
    val used = snapshot.memoryUsedBytes
    val headline = if (total > 0L) {
        val percent = SystemFormat.memoryPercent(used, total)
        SectionHeadline(
            value = "$percent%",
            caption = "${usedOfTotal(used, total)} used",
            usedPercent = percent.toDouble(),
        )
    } else {
        null
    }
    return SectionModel(HardwareSection.MEMORY, headline, null, emptyList())
}

private fun storageSection(snapshot: SystemSnapshot, temperature: SectionTemperature?): SectionModel {
    val rows = snapshot.disksList.mapIndexed { index, disk ->
        SectionRow(
            label = disk.mount.ifBlank { "Disk" },
            value = usedOfTotal(disk.usedBytes, disk.totalBytes),
            source = RowSource.Disk(index),
            usedPercent = SystemFormat.memoryPercent(disk.usedBytes, disk.totalBytes).toDouble(),
        )
    }
    return SectionModel(HardwareSection.STORAGE, null, temperature, rows)
}

private fun networkSection(snapshot: SystemSnapshot): SectionModel =
    SectionModel(
        section = HardwareSection.NETWORK,
        headline = null,
        temperature = null,
        rows = listOf(
            SectionRow("Down", SystemFormat.rate(snapshot.netRxBytesPerSec), RowSource.Derived),
            SectionRow("Up", SystemFormat.rate(snapshot.netTxBytesPerSec), RowSource.Derived),
        ),
    )

private fun cpuPercent(snapshot: SystemSnapshot): Double =
    if (snapshot.cpuUsagePercent.isFinite()) snapshot.cpuUsagePercent.coerceIn(0.0, 100.0) else 0.0

private fun usedOfTotal(used: Long, total: Long): String =
    "${SystemFormat.bytesGiB(used)} of ${SystemFormat.bytesGiB(total)}"

private fun temperatureSummary(sensor: HardwareSensor): SectionTemperature =
    SectionTemperature(
        sensorId = sensor.id,
        value = SystemFormat.sensorValue(sensor),
        level = temperatureLevel(sensor.value),
    )

private fun sensorRow(sensor: HardwareSensor): SectionRow =
    SectionRow(
        label = sensor.label.ifBlank { sensor.id.ifBlank { "Sensor" } },
        value = SystemFormat.sensorValue(sensor),
        source = RowSource.Sensor(sensor.id),
        level = if (sensor.kind == SensorKind.SENSOR_KIND_TEMPERATURE_C) {
            temperatureLevel(sensor.value)
        } else {
            null
        },
    )

private fun kindRank(kind: SensorKind): Int = when (kind) {
    SensorKind.SENSOR_KIND_TEMPERATURE_C -> 0
    SensorKind.SENSOR_KIND_FAN_RPM -> 1
    SensorKind.SENSOR_KIND_CLOCK_MHZ -> 2
    SensorKind.SENSOR_KIND_POWER_W -> 3
    SensorKind.SENSOR_KIND_PERCENT -> 4
    SensorKind.SENSOR_KIND_VOLTAGE_V -> 5
    else -> 6
}

private fun String.containsAny(keywords: List<String>): Boolean =
    keywords.any { contains(it) }

/** Title shown on section cards and on the sub-groups of the Other card. */
fun HardwareSection.title(): String = when (this) {
    HardwareSection.CPU -> "CPU"
    HardwareSection.GPU -> "GPU"
    HardwareSection.MEMORY -> "Memory"
    HardwareSection.STORAGE -> "Storage"
    HardwareSection.NETWORK -> "Network"
    HardwareSection.COOLING -> "Cooling"
    HardwareSection.BOARD_AND_POWER -> "Board and power"
}
