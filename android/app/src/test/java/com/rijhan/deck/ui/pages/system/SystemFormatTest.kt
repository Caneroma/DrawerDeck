package com.rijhan.deck.ui.pages.system

import com.rijhan.deck.proto.HardwareSensor
import com.rijhan.deck.proto.SensorKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class SystemFormatTest {
    private fun sensor(
        label: String,
        kind: SensorKind = SensorKind.SENSOR_KIND_TEMPERATURE_C,
        value: Double = 50.0,
        group: String = "CPU",
        id: String = "s1",
    ): HardwareSensor = HardwareSensor.newBuilder()
        .setId(id)
        .setLabel(label)
        .setGroup(group)
        .setKind(kind)
        .setValue(value)
        .build()

    @Test
    fun bytesGiBClampsAndFormatsOneDecimal() {
        assertEquals("0.0 GiB", SystemFormat.bytesGiB(0))
        assertEquals("0.0 GiB", SystemFormat.bytesGiB(-1))
        assertEquals("0.5 GiB", SystemFormat.bytesGiB(512L * 1024 * 1024))
        assertEquals("1.0 GiB", SystemFormat.bytesGiB(1024L * 1024 * 1024))
        assertEquals("9.5 GiB", SystemFormat.bytesGiB((9.5 * 1024 * 1024 * 1024).toLong()))
    }

    @Test
    fun memoryPercentHandlesZeroNegativeAndClamps() {
        assertEquals(0, SystemFormat.memoryPercent(100, 0))
        assertEquals(0, SystemFormat.memoryPercent(100, -5))
        assertEquals(0, SystemFormat.memoryPercent(-100, 1000))
        assertEquals(0, SystemFormat.memoryPercent(0, 1000))
        assertEquals(50, SystemFormat.memoryPercent(500, 1000))
        assertEquals(33, SystemFormat.memoryPercent(1, 3))
        assertEquals(67, SystemFormat.memoryPercent(2, 3))
        assertEquals(100, SystemFormat.memoryPercent(1500, 1000))
        assertEquals(100, SystemFormat.memoryPercent(Long.MAX_VALUE, 1))
    }

    @Test
    fun rateHandlesInvalidAndUnitBoundaries() {
        assertEquals("0 B/s", SystemFormat.rate(0.0))
        assertEquals("0 B/s", SystemFormat.rate(-10.0))
        assertEquals("0 B/s", SystemFormat.rate(Double.NaN))
        assertEquals("0 B/s", SystemFormat.rate(Double.POSITIVE_INFINITY))
        assertEquals("0 B/s", SystemFormat.rate(Double.NEGATIVE_INFINITY))
        assertEquals("500 B/s", SystemFormat.rate(500.0))
        assertEquals("999 B/s", SystemFormat.rate(999.0))
        assertEquals("1 KB/s", SystemFormat.rate(1_000.0))
        assertEquals("1.5 KB/s", SystemFormat.rate(1_500.0))
        assertEquals("640 KB/s", SystemFormat.rate(640_000.0))
        assertEquals("999 KB/s", SystemFormat.rate(999_000.0))
        assertEquals("1 MB/s", SystemFormat.rate(1_000_000.0))
        assertEquals("1.2 MB/s", SystemFormat.rate(1_234_567.0))
        assertEquals("999.9 MB/s", SystemFormat.rate(999_900_000.0))
        assertEquals("1 GB/s", SystemFormat.rate(1_000_000_000.0))
        assertEquals("1.5 GB/s", SystemFormat.rate(1_500_000_000.0))
    }

    @Test
    fun sensorUnitMapsKnownKindsAndEmptyOtherwise() {
        assertEquals("°C", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_TEMPERATURE_C))
        assertEquals("RPM", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_FAN_RPM))
        assertEquals("W", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_POWER_W))
        assertEquals("%", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_PERCENT))
        assertEquals("V", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_VOLTAGE_V))
        assertEquals("MHz", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_CLOCK_MHZ))
        assertEquals("", SystemFormat.sensorUnit(SensorKind.SENSOR_KIND_UNSPECIFIED))
        assertEquals("", SystemFormat.sensorUnit(SensorKind.UNRECOGNIZED))
    }

    @Test
    fun sensorValueFormatsByKindAndHandlesNonFinite() {
        assertEquals(
            "55.5 °C",
            SystemFormat.sensorValue(sensor("t", SensorKind.SENSOR_KIND_TEMPERATURE_C, 55.5)),
        )
        assertEquals(
            "55.0 °C",
            SystemFormat.sensorValue(sensor("t", SensorKind.SENSOR_KIND_TEMPERATURE_C, 55.0)),
        )
        assertEquals(
            "120.5 W",
            SystemFormat.sensorValue(sensor("p", SensorKind.SENSOR_KIND_POWER_W, 120.5)),
        )
        assertEquals(
            "33.0 %",
            SystemFormat.sensorValue(sensor("l", SensorKind.SENSOR_KIND_PERCENT, 33.0)),
        )
        assertEquals(
            "1.2 V",
            SystemFormat.sensorValue(sensor("v", SensorKind.SENSOR_KIND_VOLTAGE_V, 1.2)),
        )
        assertEquals(
            "1200 RPM",
            SystemFormat.sensorValue(sensor("f", SensorKind.SENSOR_KIND_FAN_RPM, 1200.4)),
        )
        assertEquals(
            "3600 MHz",
            SystemFormat.sensorValue(sensor("c", SensorKind.SENSOR_KIND_CLOCK_MHZ, 3600.0)),
        )
        assertEquals(
            "12.3",
            SystemFormat.sensorValue(sensor("u", SensorKind.SENSOR_KIND_UNSPECIFIED, 12.34)),
        )
        assertEquals(
            "12",
            SystemFormat.sensorValue(sensor("u", SensorKind.SENSOR_KIND_UNSPECIFIED, 12.0)),
        )
        assertEquals(
            "—",
            SystemFormat.sensorValue(sensor("nan", SensorKind.SENSOR_KIND_TEMPERATURE_C, Double.NaN)),
        )
        assertEquals(
            "—",
            SystemFormat.sensorValue(
                sensor("inf", SensorKind.SENSOR_KIND_TEMPERATURE_C, Double.POSITIVE_INFINITY),
            ),
        )
    }

    @Test
    fun primaryCpuTempPrefersPackageThenTctlThenFirstCpu() {
        assertNull(SystemFormat.primaryCpuTemp(emptyList()))
        assertNull(SystemFormat.primaryCpuTemp(listOf(sensor("GPU Core", group = "GPU"))))
        assertNull(SystemFormat.primaryCpuTemp(listOf(sensor("Fan", SensorKind.SENSOR_KIND_FAN_RPM, group = "CPU"))))
        assertNull(SystemFormat.primaryCpuTemp(listOf(sensor("System", group = "Mobo"))))

        val plain = sensor("CPU", id = "plain")
        assertEquals(plain, SystemFormat.primaryCpuTemp(listOf(plain)))

        val pkg = sensor("CPU Package", id = "pkg")
        val tctl = sensor("CPU Tctl", id = "tctl")
        val other = sensor("CPU", id = "other")
        assertSame(pkg, SystemFormat.primaryCpuTemp(listOf(other, tctl, pkg)))
        assertSame(tctl, SystemFormat.primaryCpuTemp(listOf(other, tctl)))
        assertSame(other, SystemFormat.primaryCpuTemp(listOf(other)))

        val lower = sensor("cpu package", id = "lower")
        assertSame(lower, SystemFormat.primaryCpuTemp(listOf(other, lower)))
    }

    @Test
    fun primaryGpuTempPrefersCoreThenFirstGpu() {
        assertNull(SystemFormat.primaryGpuTemp(emptyList()))
        assertNull(SystemFormat.primaryGpuTemp(listOf(sensor("CPU Package"))))
        assertNull(SystemFormat.primaryGpuTemp(listOf(sensor("GPU Fan", SensorKind.SENSOR_KIND_FAN_RPM, group = "GPU"))))

        val core = sensor("GPU Core", id = "core", group = "GPU")
        val hot = sensor("GPU Hot Spot", id = "hot", group = "GPU")
        val plain = sensor("GPU", id = "plain", group = "GPU")
        assertSame(core, SystemFormat.primaryGpuTemp(listOf(hot, core)))
        assertSame(hot, SystemFormat.primaryGpuTemp(listOf(hot, plain)))
        assertSame(plain, SystemFormat.primaryGpuTemp(listOf(plain)))
        val lower = sensor("gpu core", id = "lower", group = "GPU")
        assertSame(lower, SystemFormat.primaryGpuTemp(listOf(plain, lower)))
    }

    @Test
    fun uptimeFormatsDaysHoursMinutes() {
        assertEquals("0m", SystemFormat.uptime(0))
        assertEquals("0m", SystemFormat.uptime(-20))
        assertEquals("0m", SystemFormat.uptime(59))
        assertEquals("1m", SystemFormat.uptime(60))
        assertEquals("59m", SystemFormat.uptime(3_599))
        assertEquals("1h", SystemFormat.uptime(3_600))
        assertEquals("1h 1m", SystemFormat.uptime(3_660))
        assertEquals("4h 12m", SystemFormat.uptime(4 * 3_600 + 12 * 60))
        assertEquals("23h 59m", SystemFormat.uptime(86_399))
        assertEquals("1d", SystemFormat.uptime(86_400))
        assertEquals("1d 1h", SystemFormat.uptime(86_400 + 3_600))
        assertEquals("3d", SystemFormat.uptime(3 * 86_400 + 59 * 60))
        assertEquals("3d 4h", SystemFormat.uptime(3 * 86_400 + 4 * 3_600))
        assertEquals("10d", SystemFormat.uptime(10 * 86_400))
    }
}
