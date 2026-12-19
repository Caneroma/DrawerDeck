package com.rijhan.deck.ui.pages.system

import com.rijhan.deck.proto.DiskUsage
import com.rijhan.deck.proto.HardwareSensor
import com.rijhan.deck.proto.SensorKind
import com.rijhan.deck.proto.SystemSnapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SystemSectionsTest {
    private val gib = 1024L * 1024L * 1024L

    private fun sensor(
        label: String,
        group: String,
        kind: SensorKind = SensorKind.SENSOR_KIND_TEMPERATURE_C,
        value: Double = 50.0,
        id: String = "$group:$label",
    ): HardwareSensor = HardwareSensor.newBuilder()
        .setId(id)
        .setLabel(label)
        .setGroup(group)
        .setKind(kind)
        .setValue(value)
        .build()

    private fun disk(mount: String, usedGib: Long, totalGib: Long): DiskUsage = DiskUsage.newBuilder()
        .setMount(mount)
        .setUsedBytes(usedGib * gib)
        .setTotalBytes(totalGib * gib)
        .build()

    private fun snapshot(
        sensors: List<HardwareSensor> = emptyList(),
        disks: List<DiskUsage> = emptyList(),
        cpu: Double = 12.0,
        memUsedGib: Long = 5L,
        memTotalGib: Long = 16L,
        gpuLoad: Double? = null,
        gpuVramUsedGib: Long? = null,
        gpuVramTotalGib: Long? = null,
        hostname: String = "deck-pc",
        os: String = "Linux",
        uptimeSecs: Long = 3_660L,
    ): SystemSnapshot {
        val builder = SystemSnapshot.newBuilder()
            .setHostname(hostname)
            .setOsName(os)
            .setUptimeSecs(uptimeSecs)
            .setCpuUsagePercent(cpu)
            .setMemoryUsedBytes(memUsedGib * gib)
            .setMemoryTotalBytes(memTotalGib * gib)
            .setNetRxBytesPerSec(1_500.0)
            .setNetTxBytesPerSec(0.0)
            .addAllSensors(sensors)
            .addAllDisks(disks)
        gpuLoad?.let { builder.setGpuUsagePercent(it) }
        gpuVramUsedGib?.let { builder.setGpuMemoryUsedBytes(it * gib) }
        gpuVramTotalGib?.let { builder.setGpuMemoryTotalBytes(it * gib) }
        return builder.build()
    }

    private fun withUniqueIds(sensors: List<HardwareSensor>): List<HardwareSensor> =
        sensors.mapIndexed { index, sensor -> sensor.toBuilder().setId("s$index").build() }

    private data class Case(
        val group: String,
        val label: String,
        val kind: SensorKind,
        val expected: HardwareSection,
    )

    @Test
    fun classifySensorMapsLinuxAndLibreHardwareMonitorLabels() {
        val temp = SensorKind.SENSOR_KIND_TEMPERATURE_C
        val fan = SensorKind.SENSOR_KIND_FAN_RPM
        val cases = listOf(
            // Linux host labels.
            Case("GPU", "GPU Core", temp, HardwareSection.GPU),
            Case("RAM", "RAM temp", temp, HardwareSection.MEMORY),
            Case("Wi-Fi", "Wi-Fi temp", temp, HardwareSection.NETWORK),
            Case("Other", "BAT0 in0 16.8 V", SensorKind.SENSOR_KIND_VOLTAGE_V, HardwareSection.BOARD_AND_POWER),
            Case("Storage", "NVMe Composite", temp, HardwareSection.STORAGE),
            Case("Storage", "NVMe Sensor 1", temp, HardwareSection.STORAGE),
            Case("Storage", "NVMe Sensor 2", temp, HardwareSection.STORAGE),
            Case("CPU", "CPU Tctl", temp, HardwareSection.CPU),
            Case("Fans", "CPU fan 4500 RPM", fan, HardwareSection.CPU),
            // LibreHardwareMonitor style names, grouped by the ancestor path.
            Case("Intel Core i7-12700H", "CPU Package", temp, HardwareSection.CPU),
            Case("Intel Core i7-12700H", "Core #1", temp, HardwareSection.CPU),
            Case("Intel Core i7-12700H", "CPU Total", SensorKind.SENSOR_KIND_PERCENT, HardwareSection.CPU),
            Case("Intel Core i7-12700H", "CPU Package", SensorKind.SENSOR_KIND_POWER_W, HardwareSection.CPU),
            Case("NVIDIA GeForce RTX 3060", "GPU Core", temp, HardwareSection.GPU),
            Case("NVIDIA GeForce RTX 3060", "GPU Fan", fan, HardwareSection.GPU),
            Case("Samsung SSD 980", "Temperature", temp, HardwareSection.STORAGE),
            Case("Nuvoton NCT6797D", "Fan #2", fan, HardwareSection.COOLING),
            Case("Nuvoton NCT6797D", "Vcore", SensorKind.SENSOR_KIND_VOLTAGE_V, HardwareSection.BOARD_AND_POWER),
            Case("Sensors", "ACPI thermal", temp, HardwareSection.BOARD_AND_POWER),
            Case("Intel Wi-Fi 6 AX201", "Temperature", temp, HardwareSection.NETWORK),
            Case("Generic Memory", "Memory Used", SensorKind.SENSOR_KIND_PERCENT, HardwareSection.MEMORY),
            Case("Intel Core i7-12700H", "Core #1", SensorKind.SENSOR_KIND_CLOCK_MHZ, HardwareSection.CPU),
        )
        cases.forEach { case ->
            val actual = classifySensor(sensor(case.label, case.group, case.kind))
            assertEquals("${case.group} / ${case.label}", case.expected, actual)
        }
    }

    @Test
    fun temperatureLevelUsesThe70And85Thresholds() {
        assertEquals(TempLevel.NORMAL, temperatureLevel(69.9))
        assertEquals(TempLevel.WARM, temperatureLevel(70.0))
        assertEquals(TempLevel.WARM, temperatureLevel(84.9))
        assertEquals(TempLevel.HOT, temperatureLevel(85.0))
        assertEquals(TempLevel.HOT, temperatureLevel(99.0))
    }

    @Test
    fun temperatureLevelTreatsNaNInfiniteAndNegativeAsNormal() {
        assertEquals(TempLevel.NORMAL, temperatureLevel(Double.NaN))
        assertEquals(TempLevel.NORMAL, temperatureLevel(Double.POSITIVE_INFINITY))
        assertEquals(TempLevel.NORMAL, temperatureLevel(Double.NEGATIVE_INFINITY))
        assertEquals(TempLevel.NORMAL, temperatureLevel(-5.0))
        assertEquals(TempLevel.NORMAL, temperatureLevel(-0.1))
    }

    @Test
    fun primaryTemperaturePrefersPackageThenTctlThenTdieThenHottest() {
        val core = sensor("Core #1", "CPU", value = 90.0, id = "core")
        val tctl = sensor("CPU Tctl", "CPU", value = 60.0, id = "tctl")
        val package0 = sensor("CPU Package", "CPU", value = 70.0, id = "package")
        assertEquals(package0, primaryTemperature(HardwareSection.CPU, listOf(core, tctl, package0)))
        assertEquals(tctl, primaryTemperature(HardwareSection.CPU, listOf(core, tctl)))

        val tdie = sensor("Tdie", "CPU", value = 65.0, id = "tdie")
        assertEquals(tdie, primaryTemperature(HardwareSection.CPU, listOf(core, tdie)))

        val hot = sensor("Core #2", "CPU", value = 80.0, id = "hot")
        val cool = sensor("Core #3", "CPU", value = 40.0, id = "cool")
        assertEquals(hot, primaryTemperature(HardwareSection.CPU, listOf(cool, hot)))
    }

    @Test
    fun primaryTemperatureIgnoresNaNFansAndOtherSections() {
        val nan = sensor("Core #1", "CPU", value = Double.NaN, id = "nan")
        val real = sensor("Core #2", "CPU", value = 41.0, id = "real")
        assertEquals(real, primaryTemperature(HardwareSection.CPU, listOf(nan, real)))

        val fan = sensor("CPU fan", "CPU", SensorKind.SENSOR_KIND_FAN_RPM, value = 1200.0)
        val gpu = sensor("GPU Core", "GPU", value = 90.0)
        assertNull(primaryTemperature(HardwareSection.CPU, listOf(fan, gpu)))
        assertNull(primaryTemperature(HardwareSection.CPU, listOf(nan)))
    }

    @Test
    fun storageHeaderUsesTheHottestDriveTemperature() {
        val composite = sensor("NVMe Composite", "Storage", value = 40.0, id = "composite")
        val sensor1 = sensor("NVMe Sensor 1", "Storage", value = 55.0, id = "sensor1")
        val sensor2 = sensor("NVMe Sensor 2", "Storage", value = 50.0, id = "sensor2")
        assertEquals(sensor1, primaryTemperature(HardwareSection.STORAGE, listOf(composite, sensor1, sensor2)))
    }

    @Test
    fun laptopWithOnlyCpuTemperatureMemoryDiskAndNetworkProducesFourCards() {
        val snap = snapshot(
            sensors = withUniqueIds(listOf(sensor("CPU Tctl", "CPU", value = 62.0))),
            disks = listOf(disk("/", usedGib = 200, totalGib = 500)),
            cpu = 18.0,
            memUsedGib = 5,
            memTotalGib = 16,
        )
        val view = buildSections(snap)

        assertEquals(
            listOf(HardwareSection.CPU, HardwareSection.MEMORY, HardwareSection.STORAGE, HardwareSection.NETWORK),
            view.primary.map { it.section },
        )
        assertTrue(view.other.isEmpty())
        assertTrue(view.primary.all { it.hasContent })
        assertEquals("62.0 °C", view.primary.first().temperature?.value)
        assertEquals("31%", view.primary.first { it.section == HardwareSection.MEMORY }.headline?.value)
        assertEquals(
            "Up 1h 1m",
            view.footer.text.substringAfterLast(" · "),
        )
        assertTrue(view.hasTemperatureSensors)
    }

    @Test
    fun desktopWithThirtySensorsKeepsPrimaryCompactAndMovesTheRestToOther() {
        val sensors = withUniqueIds(
            buildList {
                add(sensor("CPU Package", "Intel Core i7-12700H", value = 61.0))
                for (core in 0..7) add(sensor("Core $core", "CPU", value = 40.0 + core))
                add(sensor("CPU fan", "Fans", SensorKind.SENSOR_KIND_FAN_RPM, value = 1200.0))
                for (clock in 0..3) add(sensor("Core #$clock clock", "CPU", SensorKind.SENSOR_KIND_CLOCK_MHZ, 3600.0))
                add(sensor("CPU Package", "Intel Core i7-12700H", SensorKind.SENSOR_KIND_POWER_W, 45.0))
                add(sensor("GPU Core", "NVIDIA GeForce RTX 3060", value = 58.0))
                add(sensor("GPU Hot Spot", "NVIDIA GeForce RTX 3060", value = 66.0))
                add(sensor("GPU fan", "NVIDIA GeForce RTX 3060", SensorKind.SENSOR_KIND_FAN_RPM, value = 900.0))
                add(sensor("GPU power", "NVIDIA GeForce RTX 3060", SensorKind.SENSOR_KIND_POWER_W, value = 120.0))
                add(sensor("RAM temp", "RAM", value = 38.0))
                add(sensor("Wi-Fi temp", "Wi-Fi", value = 44.0))
                add(sensor("NVMe Composite", "Storage", value = 41.0))
                add(sensor("NVMe Sensor 1", "Storage", value = 47.0))
                add(sensor("NVMe Sensor 2", "Storage", value = 39.0))
                add(sensor("Vcore", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_VOLTAGE_V, value = 1.2))
                add(sensor("+12V", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_VOLTAGE_V, value = 12.1))
                add(sensor("+5V", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_VOLTAGE_V, value = 5.0))
                add(sensor("Fan #2", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_FAN_RPM, value = 700.0))
                add(sensor("Fan #3", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_FAN_RPM, value = 650.0))
                add(sensor("ACPI thermal", "Sensors", value = 36.0))
            },
        )
        assertEquals(30, sensors.size)
        val snap = snapshot(
            sensors = sensors,
            disks = listOf(disk("/", usedGib = 300, totalGib = 900)),
            cpu = 25.0,
            gpuLoad = 40.0,
            gpuVramUsedGib = 2,
            gpuVramTotalGib = 8,
        )
        val view = buildSections(snap)

        assertEquals(
            listOf(
                HardwareSection.CPU,
                HardwareSection.GPU,
                HardwareSection.MEMORY,
                HardwareSection.STORAGE,
                HardwareSection.NETWORK,
            ),
            view.primary.map { it.section },
        )
        assertEquals("61.0 °C", view.primary[0].temperature?.value)
        assertEquals("40%", view.primary[1].headline?.value)
        assertEquals("66.0 °C", view.primary[1].temperature?.value)
        assertEquals("47.0 °C", view.primary[3].temperature?.value)
        assertTrue(view.primary.all { section -> section.rows.none { it.source is RowSource.Sensor } })
        assertEquals(27, view.otherSensorCount)
        assertEquals(
            listOf(
                HardwareSection.CPU,
                HardwareSection.GPU,
                HardwareSection.MEMORY,
                HardwareSection.STORAGE,
                HardwareSection.NETWORK,
                HardwareSection.COOLING,
                HardwareSection.BOARD_AND_POWER,
            ),
            view.other.map { it.section },
        )
    }

    @Test
    fun everySensorAndDiskAppearsExactlyOnceAcrossPrimaryAndOther() {
        val sensors = withUniqueIds(
            buildList {
                add(sensor("CPU Package", "Intel Core i7-12700H", value = 61.0))
                for (core in 0..7) add(sensor("Core $core", "CPU", value = 40.0 + core))
                add(sensor("GPU Core", "NVIDIA GeForce RTX 3060", value = 58.0))
                add(sensor("GPU Hot Spot", "NVIDIA GeForce RTX 3060", value = 66.0))
                add(sensor("GPU fan", "NVIDIA GeForce RTX 3060", SensorKind.SENSOR_KIND_FAN_RPM, value = 900.0))
                add(sensor("RAM temp", "RAM", value = 38.0))
                add(sensor("Wi-Fi temp", "Wi-Fi", value = 44.0))
                add(sensor("NVMe Composite", "Storage", value = 41.0))
                add(sensor("NVMe Sensor 1", "Storage", value = 47.0))
                add(sensor("Vcore", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_VOLTAGE_V, value = 1.2))
                add(sensor("Fan #2", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_FAN_RPM, value = 700.0))
            },
        )
        val n = sensors.size
        val m = 2
        val snap = snapshot(
            sensors = sensors,
            disks = listOf(disk("/", usedGib = 300, totalGib = 900), disk("/data", usedGib = 1, totalGib = 2)),
            gpuLoad = 40.0,
            gpuVramUsedGib = 2,
            gpuVramTotalGib = 8,
        )
        val view = buildSections(snap)

        val sensorIds = view.primary.mapNotNull { it.temperature?.sensorId } +
            view.primary.flatMap { section ->
                section.rows.mapNotNull { (it.source as? RowSource.Sensor)?.id }
            } +
            view.other.flatMap { group ->
                group.rows.mapNotNull { (it.source as? RowSource.Sensor)?.id }
            }
        assertEquals(sensors.map { it.id }.sorted(), sensorIds.sorted())
        assertEquals(sensorIds.size, sensorIds.toSet().size)

        val diskRows = view.primary.mapNotNull { it.diskSpace }.sumOf { it.primaryRows.size + it.alsoMounted.size }
        assertEquals(m, diskRows)

        val derivedRows = view.primary.flatMap { it.rows }.count { it.source == RowSource.Derived }
        assertEquals(3, derivedRows)

        val totalRows = view.primary.sumOf { section ->
            section.rows.size + (if (section.temperature != null) 1 else 0) +
                (section.diskSpace?.let { it.primaryRows.size + it.alsoMounted.size } ?: 0)
        } + view.other.sumOf { it.rows.size }
        assertEquals(n + m + derivedRows, totalRows)
    }

    @Test
    fun otherRowsKeepTheirSectionOrderWithTemperaturesFirstAndStableWithinKind() {
        val sensors = withUniqueIds(
            listOf(
                sensor("Core #1", "CPU", value = 40.0),
                sensor("Core #2", "CPU", value = 80.0),
                sensor("CPU fan", "CPU", SensorKind.SENSOR_KIND_FAN_RPM, value = 1200.0),
                sensor("Core #3", "CPU", value = 50.0),
                sensor("CPU clock", "CPU", SensorKind.SENSOR_KIND_CLOCK_MHZ, value = 3600.0),
            ),
        )
        val view = buildSections(snapshot(sensors = sensors))

        assertEquals("Core #2", sensors[1].label)
        assertEquals(
            listOf("Core #1", "Core #3", "CPU fan", "CPU clock"),
            view.other.single { it.section == HardwareSection.CPU }.rows.map { it.label },
        )
    }

    @Test
    fun gpuSectionIsHiddenWhenTheHostReportsNoGpuData() {
        val view = buildSections(snapshot(sensors = withUniqueIds(listOf(sensor("CPU Tctl", "CPU")))))
        assertFalse(view.primary.any { it.section == HardwareSection.GPU })
    }

    @Test
    fun gpuSectionShowsLoadAndVramWhenPresent() {
        val view = buildSections(
            snapshot(gpuLoad = 40.0, gpuVramUsedGib = 2, gpuVramTotalGib = 8),
        )
        val gpu = view.primary.single { it.section == HardwareSection.GPU }
        assertEquals("40%", gpu.headline?.value)
        assertEquals(40.0, gpu.headline?.usedPercent ?: -1.0, 0.0)
        assertEquals("VRAM", gpu.rows.single().label)
        assertEquals("2.0 GiB of 8.0 GiB", gpu.rows.single().value)
    }

    @Test
    fun snapshotWithoutSensorsReportsNoTemperaturesAndNoOtherCard() {
        val view = buildSections(snapshot())

        assertFalse(view.hasTemperatureSensors)
        assertTrue(view.other.isEmpty())
        assertNull(view.primary.first().temperature)
        assertEquals(
            listOf(HardwareSection.CPU, HardwareSection.MEMORY, HardwareSection.NETWORK),
            view.primary.map { it.section },
        )
    }

    @Test
    fun fanOnlySnapshotHasNoTemperatureSensors() {
        val view = buildSections(
            snapshot(sensors = withUniqueIds(listOf(sensor("Fan #2", "Nuvoton NCT6797D", SensorKind.SENSOR_KIND_FAN_RPM)))),
        )
        assertFalse(view.hasTemperatureSensors)
        assertEquals(listOf(HardwareSection.COOLING), view.other.map { it.section })
    }

    @Test
    fun memoryCardIsHiddenWhenTotalIsUnknown() {
        val view = buildSections(snapshot(memTotalGib = 0L))
        assertFalse(view.primary.any { it.section == HardwareSection.MEMORY })
    }

    private val withGpu = listOf(
        HardwareSection.CPU,
        HardwareSection.GPU,
        HardwareSection.MEMORY,
        HardwareSection.STORAGE,
        HardwareSection.NETWORK,
    )
    private val withoutGpu = listOf(HardwareSection.CPU, HardwareSection.MEMORY, HardwareSection.STORAGE)

    @Test
    fun primarySpansOneColumnGivesEverySectionOneCell() {
        assertEquals(listOf(1, 1, 1, 1, 1), primarySpans(withGpu, columns = 1))
        assertEquals(listOf(1, 1, 1), primarySpans(withoutGpu, columns = 1))
        assertEquals(listOf(1, 1), primarySpans(listOf(HardwareSection.CPU, HardwareSection.MEMORY), columns = 1))
    }

    @Test
    fun primarySpansTwoColumnsPutCpuBesideGpu() {
        assertEquals(listOf(1, 1, 1, 1, 1), primarySpans(withGpu, columns = 2))
    }

    @Test
    fun twoColumnsWithGpuPlaceCpuAndGpuAdjacentAsTheFirstRow() {
        val view = buildSections(snapshot(disks = listOf(disk("/", usedGib = 200, totalGib = 500)), gpuLoad = 40.0))
        val sections = view.primary.map { it.section }
        assertEquals(listOf(HardwareSection.CPU, HardwareSection.GPU), sections.take(2))
        assertEquals(listOf(1, 1), primarySpans(sections, columns = 2).take(2))
    }

    @Test
    fun primarySpansTwoColumnsWithoutGpuSpanCpuOnlyWhenFewerThanThreeSections() {
        assertEquals(listOf(2, 1), primarySpans(listOf(HardwareSection.CPU, HardwareSection.MEMORY), columns = 2))
        assertEquals(listOf(1, 1, 1), primarySpans(withoutGpu, columns = 2))
    }

    @Test
    fun primarySpansThreeColumnsPutCpuBesideGpuAtOneCellEach() {
        assertEquals(listOf(1, 1, 1, 1, 1), primarySpans(withGpu, columns = 3))
    }

    @Test
    fun primarySpansThreeColumnsWithoutGpuSpanCpuOnlyWhenFewerThanThreeSections() {
        assertEquals(listOf(3, 1), primarySpans(listOf(HardwareSection.CPU, HardwareSection.MEMORY), columns = 3))
        assertEquals(listOf(1, 1, 1), primarySpans(withoutGpu, columns = 3))
    }

    @Test
    fun primarySpansReturnsOneEntryPerSectionForAnEmptyOrPartialList() {
        assertEquals(emptyList<Int>(), primarySpans(emptyList(), columns = 2))
        assertEquals(listOf(1), primarySpans(listOf(HardwareSection.GPU), columns = 2))
    }

    @Test
    fun footerJoinsNonBlankFieldsAndOmitsBlankOnes() {
        assertEquals(
            "deck-pc · Ubuntu 24.04 · Up 1d 1h",
            buildFooter("deck-pc", "Ubuntu 24.04", 90_000L).text,
        )
        assertEquals("Up 1m", buildFooter("", "  ", 60L).text)
        assertEquals("deck · Up 1h", buildFooter(" deck ", "", 3_600L).text)
        assertEquals("Windows 11 · Up 0m", buildFooter("", "Windows 11", 0L).text)
    }

    private fun gibBytes(value: Double): Long = (value * gib).toLong()

    private fun mountOf(mount: String, usedBytes: Long, totalBytes: Long): DiskUsage =
        DiskUsage.newBuilder()
            .setMount(mount)
            .setUsedBytes(usedBytes)
            .setTotalBytes(totalBytes)
            .build()

    /** The disk list a real Linux host reported: btrfs subvolumes, a boot partition and two AppImage mounts. */
    private fun realHostDisks(): List<DiskUsage> {
        val btrfsUsed = gibBytes(218.6)
        val btrfsTotal = gibBytes(476.4)
        val subvolumes = listOf("/", "/srv", "/root", "/home", "/var/cache", "/var/tmp", "/var/log")
            .map { mountOf(it, btrfsUsed, btrfsTotal) }
        return subvolumes + listOf(
            mountOf("/boot/efi", usedBytes = 0L, totalBytes = gibBytes(0.5)),
            mountOf("/tmp/.mount_deckAb12Xy/", usedBytes = gibBytes(2.0), totalBytes = gibBytes(2.0)),
            mountOf("/tmp/.mount_deckCd34Zq/", usedBytes = gibBytes(1.2), totalBytes = gibBytes(1.2)),
        )
    }

    @Test
    fun realHostMountsCollapseToOneRootVolumeWithTheRestHidden() {
        val disks = realHostDisks()
        val view = classifyVolumes(disks)

        assertEquals(listOf("/"), view.primary.map { it.volume.value.mount })
        assertEquals(6, view.primary.single().mergedCount)
        assertEquals(
            listOf(
                "/srv",
                "/root",
                "/home",
                "/var/cache",
                "/var/tmp",
                "/var/log",
                "/boot/efi",
                "/tmp/.mount_deckAb12Xy/",
                "/tmp/.mount_deckCd34Zq/",
            ),
            view.hidden.map { it.value.mount },
        )
        assertEquals(disks.size, view.primary.size + view.hidden.size)
    }

    @Test
    fun realHostSnapshotShowsOneDiskSpaceCardWithTheVolumesBehindTheDropDown() {
        val view = buildSections(snapshot(disks = realHostDisks()))

        val storage = view.primary.single { it.section == HardwareSection.STORAGE }
        assertTrue(storage.rows.isEmpty())
        val diskSpace = requireNotNull(storage.diskSpace)
        assertEquals(
            DiskSummary(
                usedBytes = gibBytes(218.6),
                totalBytes = gibBytes(476.4),
                percent = 46,
                volumeCount = 1,
                mountCount = 10,
            ),
            diskSpace.summary,
        )

        val row = diskSpace.primaryRows.single()
        assertEquals("/", row.label)
        assertEquals("+6 more mounts", row.note)
        assertEquals("218.6 GiB of 476.4 GiB", row.value)
        assertEquals(MeterLevel.NORMAL, row.meterLevel)
        assertEquals(46.0, row.usedPercent ?: -1.0, 0.0)

        assertEquals(9, diskSpace.alsoMounted.size)
        assertTrue(diskSpace.alsoMounted.all { it.usedPercent == null && it.meterLevel == null })
        assertEquals("/boot/efi", diskSpace.alsoMounted[6].label)
        assertEquals("0.0 GiB of 0.5 GiB", diskSpace.alsoMounted[6].value)
        assertTrue(view.other.none { it.title == "Other volumes" })
    }

    @Test
    fun everyDiskAppearsExactlyOnceAcrossTheDiskSpaceCardAndOtherSensors() {
        val disks = realHostDisks()
        val view = buildSections(snapshot(disks = disks))

        val diskSpace = requireNotNull(view.primary.single { it.section == HardwareSection.STORAGE }.diskSpace)
        val indexes = (diskSpace.primaryRows + diskSpace.alsoMounted)
            .mapNotNull { (it.source as? RowSource.Disk)?.index }
        assertEquals(disks.indices.toList(), indexes.sorted())

        val otherDiskRows = view.other.flatMap { it.rows }.count { it.source is RowSource.Disk }
        assertEquals(0, otherDiskRows)
    }

    @Test
    fun diskSummaryOfOneVolumeWithNoMergedOrHiddenMountsHasOneMount() {
        val summary = diskSummary(classifyVolumes(listOf(mountOf("/", gibBytes(50.0), gibBytes(200.0)))))
        assertEquals(
            DiskSummary(gibBytes(50.0), gibBytes(200.0), percent = 25, volumeCount = 1, mountCount = 1),
            summary,
        )
    }

    @Test
    fun diskSummarySumsSeveralDistinctPrimaryVolumes() {
        val summary = diskSummary(
            classifyVolumes(
                listOf(
                    mountOf("/", gibBytes(100.0), gibBytes(200.0)),
                    mountOf("/data", gibBytes(300.0), gibBytes(800.0)),
                ),
            ),
        )
        assertEquals(gibBytes(400.0), summary.usedBytes)
        assertEquals(gibBytes(1000.0), summary.totalBytes)
        assertEquals(40, summary.percent)
        assertEquals(2, summary.volumeCount)
        assertEquals(2, summary.mountCount)
    }

    @Test
    fun diskSummaryCountsMergedMountsOnceInTheTotalsButAllMountsInTheCount() {
        val summary = diskSummary(classifyVolumes(realHostDisks()))
        assertEquals(gibBytes(218.6), summary.usedBytes)
        assertEquals(gibBytes(476.4), summary.totalBytes)
        assertEquals(1, summary.volumeCount)
        assertEquals(10, summary.mountCount)
    }

    @Test
    fun diskSummaryOfNoMountsIsEmpty() {
        val summary = diskSummary(classifyVolumes(emptyList()))
        assertEquals(DiskSummary(0L, 0L, percent = 0, volumeCount = 0, mountCount = 0), summary)
    }

    @Test
    fun diskSummaryWithOnlyHiddenMountsReportsNoPrimaryVolume() {
        val summary = diskSummary(classifyVolumes(listOf(mountOf("/boot/efi", 0L, gibBytes(0.5)))))
        assertEquals(DiskSummary(0L, 0L, percent = 0, volumeCount = 0, mountCount = 1), summary)
    }

    @Test
    fun noDisksHidesTheDiskSpaceCardAndLeavesTheStorageTemperatureInOther() {
        val sensors = withUniqueIds(
            listOf(sensor("NVMe Composite", "Storage", value = 41.0)),
        )
        val view = buildSections(snapshot(sensors = sensors))

        assertFalse(view.primary.any { it.section == HardwareSection.STORAGE })
        assertEquals(listOf("NVMe Composite"), view.other.single { it.section == HardwareSection.STORAGE }.rows.map { it.label })
    }

    @Test
    fun onlyHiddenMountsShowTheCardWithNoPrimaryVolumeAndTheMountsBehindTheDropDown() {
        val view = buildSections(snapshot(disks = listOf(mountOf("/boot/efi", 0L, gibBytes(0.5)))))

        val diskSpace = requireNotNull(view.primary.single { it.section == HardwareSection.STORAGE }.diskSpace)
        assertEquals(0, diskSpace.summary.volumeCount)
        assertEquals(1, diskSpace.summary.mountCount)
        assertTrue(diskSpace.primaryRows.isEmpty())
        assertEquals(listOf("/boot/efi"), diskSpace.alsoMounted.map { it.label })
    }

    @Test
    fun singleVolumeWithNothingElseMountedHasNoVolumesDropDownContent() {
        val view = buildSections(snapshot(disks = listOf(mountOf("/", gibBytes(10.0), gibBytes(100.0)))))

        val diskSpace = requireNotNull(view.primary.single { it.section == HardwareSection.STORAGE }.diskSpace)
        assertEquals(1, diskSpace.summary.mountCount)
        assertTrue(diskSpace.alsoMounted.isEmpty())
    }

    @Test
    fun pseudoAndTransientMountsAreHiddenWholePathSegmentsOnly() {
        val hiddenMounts = listOf(
            "/tmp",
            "/tmp/.mount_x/",
            "/run/user/1000",
            "/snap/core22/1",
            "/var/lib/docker/overlay2",
            "/var/lib/containers/storage",
            "/dev/shm",
            "/sys/fs/cgroup",
            "/proc",
            "/home/user/.mount_app",
        )
        hiddenMounts.forEach { mount ->
            val view = classifyVolumes(listOf(mountOf(mount, gibBytes(10.0), gibBytes(20.0))))
            assertTrue(mount, view.primary.isEmpty())
            assertEquals(mount, listOf(mount), view.hidden.map { it.value.mount })
        }

        val keptMounts = listOf("/", "/home", "/developer", "/devdata", "/system", "/var/lib/dockerfiles")
        keptMounts.forEach { mount ->
            val view = classifyVolumes(listOf(mountOf(mount, gibBytes(10.0), gibBytes(20.0))))
            assertEquals(mount, listOf(mount), view.primary.map { it.volume.value.mount })
            assertTrue(mount, view.hidden.isEmpty())
        }
    }

    @Test
    fun volumesUnderOneGibAreHiddenIncludingReadOnlyImages() {
        val cases = listOf(
            Triple("/boot", gibBytes(0.5), gibBytes(0.2)),
            Triple("/snap-like-image", gibBytes(0.9), gibBytes(0.9)),
            Triple("/empty", 0L, 0L),
        )
        cases.forEach { (mount, total, used) ->
            val view = classifyVolumes(listOf(mountOf(mount, used, total)))
            assertTrue(mount, view.primary.isEmpty())
            assertEquals(listOf(mount), view.hidden.map { it.value.mount })
        }

        val exactlyOneGib = classifyVolumes(listOf(mountOf("/exact", gibBytes(0.5), gibBytes(1.0))))
        assertEquals(listOf("/exact"), exactlyOneGib.primary.map { it.volume.value.mount })
    }

    @Test
    fun identicalVolumesMergeUnderTheShortestMountAndNoteTheCount() {
        val view = classifyVolumes(
            listOf(
                mountOf("/data/long", gibBytes(100.0), gibBytes(200.0)),
                mountOf("/a", gibBytes(100.0), gibBytes(200.0)),
                mountOf("/abc", gibBytes(100.0), gibBytes(200.0)),
                mountOf("/x", gibBytes(1.0), gibBytes(2.0)),
            ),
        )
        assertEquals(listOf("/a", "/x"), view.primary.map { it.volume.value.mount })
        assertEquals(listOf(2, 0), view.primary.map { it.mergedCount })
        assertEquals(listOf("/data/long", "/abc"), view.hidden.map { it.value.mount })

        val single = buildSections(
            snapshot(
                disks = listOf(
                    mountOf("/a", gibBytes(100.0), gibBytes(200.0)),
                    mountOf("/abc", gibBytes(100.0), gibBytes(200.0)),
                ),
            ),
        ).primary.single { it.section == HardwareSection.STORAGE }.diskSpace!!.primaryRows.single()
        assertEquals("+1 more mount", single.note)
    }

    @Test
    fun primaryVolumesAreLargestFirst() {
        val view = classifyVolumes(
            listOf(
                mountOf("/small", gibBytes(99.0), gibBytes(100.0)),
                mountOf("/big", gibBytes(10.0), gibBytes(300.0)),
                mountOf("/mid", gibBytes(10.0), gibBytes(200.0)),
            ),
        )
        assertEquals(listOf("/big", "/mid", "/small"), view.primary.map { it.volume.value.mount })
    }

    @Test
    fun volumeMeterLevelUsesThe85And95Thresholds() {
        assertEquals(MeterLevel.NORMAL, volumeMeterLevel(84.9))
        assertEquals(MeterLevel.WARM, volumeMeterLevel(85.0))
        assertEquals(MeterLevel.WARM, volumeMeterLevel(94.9))
        assertEquals(MeterLevel.HOT, volumeMeterLevel(95.0))
        assertEquals(MeterLevel.NORMAL, volumeMeterLevel(Double.NaN))
    }

    @Test
    fun hotVolumeGetsAHotMeterLevelWhileHiddenVolumesNeverHaveMeters() {
        val view = buildSections(
            snapshot(
                disks = listOf(
                    mountOf("/", gibBytes(96.0), gibBytes(100.0)),
                    mountOf("/tmp/.mount_app/", gibBytes(1.0), gibBytes(1.0)),
                ),
            ),
        )
        val diskSpace = requireNotNull(view.primary.single { it.section == HardwareSection.STORAGE }.diskSpace)
        assertEquals(MeterLevel.HOT, diskSpace.primaryRows.single().meterLevel)
        val hidden = diskSpace.alsoMounted.single()
        assertNull(hidden.usedPercent)
        assertNull(hidden.meterLevel)
    }

    private fun primaryTemperature(section: HardwareSection, sensors: List<HardwareSensor>): HardwareSensor? =
        primaryTemperatureIndex(section, sensors)?.let { sensors[it] }
}
