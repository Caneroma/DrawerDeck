package com.rijhan.deck.ui.pages.system

import com.rijhan.deck.proto.DiskUsage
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

/** Colour band of a storage meter: lime normally, amber from 85 percent, red from 95 percent. */
enum class MeterLevel { NORMAL, WARM, HOT }

data class SectionRow(
    val label: String,
    val value: String,
    val source: RowSource,
    val usedPercent: Double? = null,
    val level: TempLevel? = null,
    val meterLevel: MeterLevel? = null,
    val note: String? = null,
)

data class SectionModel(
    val section: HardwareSection,
    val headline: SectionHeadline?,
    val temperature: SectionTemperature?,
    val rows: List<SectionRow>,
    val diskSpace: DiskSpace? = null,
) {
    val hasContent: Boolean
        get() = headline != null || temperature != null || rows.isNotEmpty() || diskSpace != null
}

/** The Disk space card: the summary, then the volume rows behind its Volumes drop-down. */
data class DiskSpace(
    val summary: DiskSummary,
    val primaryRows: List<SectionRow>,
    val alsoMounted: List<SectionRow>,
)

/**
 * Totals over the primary volumes. [volumeCount] is the number of primary volumes. [mountCount]
 * is every mount reported: the primary volumes plus the hidden list, which already holds the
 * mounts merged into a primary volume.
 */
data class DiskSummary(
    val usedBytes: Long,
    val totalBytes: Long,
    val percent: Int,
    val volumeCount: Int,
    val mountCount: Int,
)

/** Secondary sensors of one hardware group, shown inside the collapsed Other card. */
data class OtherGroup(
    val section: HardwareSection,
    val rows: List<SectionRow>,
) {
    val title: String
        get() = section.title()
}

/**
 * Storage volumes after tidying. [primary] are the volumes shown in the main view, largest first.
 * [hidden] holds every mount that is not in [primary] and is not a duplicate of one: pseudo and
 * transient mounts, tiny partitions and the mounts merged into a primary row. Indexes refer to the
 * original disk list.
 */
data class VolumeView(
    val primary: List<VolumeRow>,
    val hidden: List<IndexedValue<DiskUsage>>,
)

/** One primary volume. [mergedCount] counts the identical mounts folded into this row. */
data class VolumeRow(
    val volume: IndexedValue<DiskUsage>,
    val mergedCount: Int,
)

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
private const val OneGiB = 1024L * 1024L * 1024L
private const val WarmMeterPercent = 85.0
private const val HotMeterPercent = 95.0

/** Mounts that are never a user's disk, matched on whole path segments. */
private val PseudoMountPaths = listOf(
    "/tmp", "/run", "/snap", "/var/lib/docker", "/var/lib/containers", "/dev", "/sys", "/proc",
)
private const val TransientMountMarker = "/.mount_"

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

/**
 * Splits the reported mounts into the volumes shown in the main view and the ones that move to
 * Other. Pseudo and transient mounts and volumes under 1 GiB (boot and EFI partitions, read-only
 * images) are hidden. Volumes with identical total and used bytes are one filesystem: the shortest
 * mount path represents them and the rest are merged away.
 */
fun classifyVolumes(disks: List<DiskUsage>): VolumeView {
    val hidden = mutableListOf<IndexedValue<DiskUsage>>()
    val kept = mutableListOf<IndexedValue<DiskUsage>>()
    disks.forEachIndexed { index, disk ->
        val volume = IndexedValue(index, disk)
        if (isPseudoMount(disk.mount) || disk.totalBytes < OneGiB) hidden.add(volume) else kept.add(volume)
    }
    val rows = kept.groupBy { it.value.totalBytes to it.value.usedBytes }.values.map { members ->
        val representative = members.minBy { it.value.mount.length }
        members.filter { it.index != representative.index }.forEach { hidden.add(it) }
        VolumeRow(volume = representative, mergedCount = members.size - 1)
    }.sortedByDescending { it.volume.value.totalBytes }
    return VolumeView(primary = rows, hidden = hidden.sortedBy { it.index })
}

fun volumeMeterLevel(usedPercent: Double): MeterLevel = when {
    usedPercent.isNaN() -> MeterLevel.NORMAL
    usedPercent >= HotMeterPercent -> MeterLevel.HOT
    usedPercent >= WarmMeterPercent -> MeterLevel.WARM
    else -> MeterLevel.NORMAL
}

private fun isPseudoMount(mount: String): Boolean =
    mount.contains(TransientMountMarker) ||
        PseudoMountPaths.any { path -> mount == path || mount.startsWith("$path/") }

/**
 * Width of each primary section in columns, aligned with [sections] (display order). With one
 * column every section takes it. With two or more, a CPU without a GPU spans the full row while
 * fewer than three sections are shown, and every other section takes one column. CPU and GPU are
 * first in display order, so they sit side by side whenever a GPU is present.
 */
fun primarySpans(sections: List<HardwareSection>, columns: Int): List<Int> {
    if (columns <= 1) return sections.map { 1 }
    val hasGpu = HardwareSection.GPU in sections
    val cpuSpansRow = !hasGpu && sections.size < CpuFullWidthBelowSections
    return sections.map { section ->
        if (section == HardwareSection.CPU && cpuSpansRow) columns else 1
    }
}

/**
 * Summary of the primary volumes only. Merged and hidden mounts add nothing to the totals, since
 * they are the same filesystem or not real disks.
 */
fun diskSummary(volumes: VolumeView): DiskSummary {
    val primary = volumes.primary
    val used = primary.sumOf { it.volume.value.usedBytes }
    val total = primary.sumOf { it.volume.value.totalBytes }
    return DiskSummary(
        usedBytes = used,
        totalBytes = total,
        percent = SystemFormat.memoryPercent(used, total),
        volumeCount = primary.size,
        mountCount = primary.size + volumes.hidden.size,
    )
}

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
    // Without any disk there is no Disk space card to show a drive temperature in, so the
    // storage sensors stay in Other sensors.
    val headerSections = if (snapshot.disksList.isEmpty()) {
        HeaderTemperatureSections - HardwareSection.STORAGE
    } else {
        HeaderTemperatureSections
    }
    val headerIndex: Map<HardwareSection, Int?> = headerSections.associateWith { section ->
        primaryTemperatureIndex(section, sensors, sectionOf)
    }
    val consumed = headerIndex.values.filterNotNull().toSet()
    fun header(section: HardwareSection): SectionTemperature? =
        headerIndex[section]?.let { temperatureSummary(sensors[it]) }
    val volumes = classifyVolumes(snapshot.disksList)

    val primary = listOf(
        cpuSection(snapshot, header(HardwareSection.CPU)),
        gpuSection(snapshot, header(HardwareSection.GPU)),
        memorySection(snapshot),
        storageSection(volumes, header(HardwareSection.STORAGE)),
        networkSection(snapshot),
    ).filter { it.hasContent }

    val other = HardwareSection.entries.mapNotNull { section ->
        val rows = sensors.indices
            .filter { it !in consumed && sectionOf[it] == section }
            .sortedBy { kindRank(sensors[it].kind) }
            .map { sensorRow(sensors[it]) }
        rows.takeIf { it.isNotEmpty() }?.let { OtherGroup(section, it) }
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

private fun storageSection(volumes: VolumeView, temperature: SectionTemperature?): SectionModel {
    val hasDisks = volumes.primary.isNotEmpty() || volumes.hidden.isNotEmpty()
    val diskSpace = if (hasDisks) {
        DiskSpace(
            summary = diskSummary(volumes),
            primaryRows = volumes.primary.map(::primaryVolumeRow),
            alsoMounted = volumes.hidden.map(::hiddenVolumeRow),
        )
    } else {
        null
    }
    return SectionModel(HardwareSection.STORAGE, null, temperature, emptyList(), diskSpace)
}

private fun primaryVolumeRow(row: VolumeRow): SectionRow {
    val disk = row.volume.value
    val percent = SystemFormat.memoryPercent(disk.usedBytes, disk.totalBytes).toDouble()
    return SectionRow(
        label = disk.mount.ifBlank { "Disk" },
        value = usedOfTotal(disk.usedBytes, disk.totalBytes),
        source = RowSource.Disk(row.volume.index),
        usedPercent = percent,
        meterLevel = volumeMeterLevel(percent),
        note = mergedNote(row.mergedCount),
    )
}

private fun hiddenVolumeRow(volume: IndexedValue<DiskUsage>): SectionRow =
    SectionRow(
        label = volume.value.mount.ifBlank { "Disk" },
        value = usedOfTotal(volume.value.usedBytes, volume.value.totalBytes),
        source = RowSource.Disk(volume.index),
    )

private fun mergedNote(mergedCount: Int): String? = when (mergedCount) {
    0 -> null
    1 -> "+1 more mount"
    else -> "+$mergedCount more mounts"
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
