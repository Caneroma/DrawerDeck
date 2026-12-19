package com.rijhan.deck.ui.pages.system

import com.rijhan.deck.proto.HardwareSensor
import com.rijhan.deck.proto.SensorKind
import java.util.Locale
import kotlin.math.roundToInt

/** Pure formatting helpers for the System page. No Compose or Android dependencies. */
object SystemFormat {
    private const val GIB = 1024.0 * 1024.0 * 1024.0

    fun bytesGiB(bytes: Long): String {
        val v = if (bytes <= 0L) 0.0 else bytes / GIB
        return String.format(Locale.US, "%.1f GiB", v)
    }

    fun memoryPercent(used: Long, total: Long): Int {
        if (total <= 0L) return 0
        val safeUsed = used.coerceAtLeast(0L)
        val percent = (safeUsed * 100.0 / total).roundToInt()
        return percent.coerceIn(0, 100)
    }

    fun rate(bytesPerSec: Double): String {
        if (!bytesPerSec.isFinite() || bytesPerSec <= 0.0) return "0 B/s"
        return when {
            bytesPerSec < 1_000.0 -> "${bytesPerSec.roundToInt()} B/s"
            bytesPerSec < 1_000_000.0 -> "${oneDecimalTrimmed(bytesPerSec / 1_000.0)} KB/s"
            bytesPerSec < 1_000_000_000.0 -> "${oneDecimalTrimmed(bytesPerSec / 1_000_000.0)} MB/s"
            else -> "${oneDecimalTrimmed(bytesPerSec / 1_000_000_000.0)} GB/s"
        }
    }

    fun sensorUnit(kind: SensorKind): String = when (kind) {
        SensorKind.SENSOR_KIND_TEMPERATURE_C -> "°C"
        SensorKind.SENSOR_KIND_FAN_RPM -> "RPM"
        SensorKind.SENSOR_KIND_POWER_W -> "W"
        SensorKind.SENSOR_KIND_PERCENT -> "%"
        SensorKind.SENSOR_KIND_VOLTAGE_V -> "V"
        SensorKind.SENSOR_KIND_CLOCK_MHZ -> "MHz"
        else -> ""
    }

    fun sensorValue(sensor: HardwareSensor): String {
        val value = sensor.value
        if (!value.isFinite()) return "—"
        val unit = sensorUnit(sensor.kind)
        return when (sensor.kind) {
            SensorKind.SENSOR_KIND_TEMPERATURE_C,
            SensorKind.SENSOR_KIND_POWER_W,
            SensorKind.SENSOR_KIND_PERCENT,
            SensorKind.SENSOR_KIND_VOLTAGE_V,
            -> "${String.format(Locale.US, "%.1f", value)} $unit"
            SensorKind.SENSOR_KIND_FAN_RPM,
            SensorKind.SENSOR_KIND_CLOCK_MHZ,
            -> "${value.roundToInt()} $unit"
            else -> {
                val number = oneDecimalTrimmed(value)
                if (unit.isEmpty()) number else "$number $unit"
            }
        }
    }

    fun primaryCpuTemp(sensors: List<HardwareSensor>): HardwareSensor? {
        val temps = sensors.filter {
            it.kind == SensorKind.SENSOR_KIND_TEMPERATURE_C &&
                it.label.uppercase(Locale.US).contains("CPU")
        }
        if (temps.isEmpty()) return null
        return temps.firstOrNull { it.label.uppercase(Locale.US).contains("PACKAGE") }
            ?: temps.firstOrNull { it.label.uppercase(Locale.US).contains("TCTL") }
            ?: temps.first()
    }

    fun primaryGpuTemp(sensors: List<HardwareSensor>): HardwareSensor? {
        val temps = sensors.filter {
            it.kind == SensorKind.SENSOR_KIND_TEMPERATURE_C &&
                it.label.uppercase(Locale.US).contains("GPU")
        }
        if (temps.isEmpty()) return null
        return temps.firstOrNull { it.label.uppercase(Locale.US).contains("CORE") }
            ?: temps.first()
    }

    fun uptime(seconds: Long): String {
        val s = seconds.coerceAtLeast(0L)
        val days = s / 86_400L
        val hours = (s % 86_400L) / 3_600L
        val minutes = (s % 3_600L) / 60L
        return when {
            days > 0L -> if (hours > 0L) "${days}d ${hours}h" else "${days}d"
            hours > 0L -> if (minutes > 0L) "${hours}h ${minutes}m" else "${hours}h"
            else -> "${minutes}m"
        }
    }

    private fun oneDecimalTrimmed(value: Double): String =
        String.format(Locale.US, "%.1f", value).removeSuffix(".0")
}
