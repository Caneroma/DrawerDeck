// Pure formatting rules for the System page, ported from the Android SystemFormat rules.
// No DOM here. Temperature levels keep the Android names (normal, warm, hot); the view maps them.

const GIB = 1024 * 1024 * 1024;

const UNITS = Object.freeze({
  SENSOR_KIND_TEMPERATURE_C: '°C',
  SENSOR_KIND_FAN_RPM: 'RPM',
  SENSOR_KIND_POWER_W: 'W',
  SENSOR_KIND_PERCENT: '%',
  SENSOR_KIND_VOLTAGE_V: 'V',
  SENSOR_KIND_CLOCK_MHZ: 'MHz',
});

const ONE_DECIMAL_KINDS = new Set(['SENSOR_KIND_TEMPERATURE_C', 'SENSOR_KIND_POWER_W', 'SENSOR_KIND_PERCENT', 'SENSOR_KIND_VOLTAGE_V']);
const WHOLE_KINDS = new Set(['SENSOR_KIND_FAN_RPM', 'SENSOR_KIND_CLOCK_MHZ']);

export function bytesGiB(bytes) {
  const value = bytes > 0 ? bytes / GIB : 0;
  return `${value.toFixed(1)} GiB`;
}

export function memoryPercent(used, total) {
  if (!(total > 0)) return 0;
  const safeUsed = Math.max(0, used || 0);
  return Math.min(100, Math.max(0, Math.round((safeUsed * 100) / total)));
}

// "512 B/s", "1.5 KB/s", "1.2 MB/s" or "1 GB/s", with decimal units as in the Android client.
export function rate(bytesPerSec) {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return '0 B/s';
  if (bytesPerSec < 1_000) return `${Math.round(bytesPerSec)} B/s`;
  if (bytesPerSec < 1_000_000) return `${oneDecimalTrimmed(bytesPerSec / 1_000)} KB/s`;
  if (bytesPerSec < 1_000_000_000) return `${oneDecimalTrimmed(bytesPerSec / 1_000_000)} MB/s`;
  return `${oneDecimalTrimmed(bytesPerSec / 1_000_000_000)} GB/s`;
}

export function sensorUnit(kind) {
  return UNITS[kind] ?? '';
}

// The reading of one sensor with its unit. A value that is not a number reads as a dash.
export function sensorValue(sensor) {
  const value = sensor.value;
  if (!Number.isFinite(value)) return '—';
  const unit = sensorUnit(sensor.kind);
  if (ONE_DECIMAL_KINDS.has(sensor.kind)) return `${value.toFixed(1)} ${unit}`;
  if (WHOLE_KINDS.has(sensor.kind)) return `${Math.round(value)} ${unit}`;
  const number = oneDecimalTrimmed(value);
  return unit === '' ? number : `${number} ${unit}`;
}

// Below 70 °C is normal, 70 up to 85 °C is warm and 85 °C or more is hot. Readings that are not
// real temperatures (NaN, infinite, negative) count as normal.
export function temperatureLevel(celsius) {
  if (!Number.isFinite(celsius) || celsius < 0) return 'normal';
  if (celsius >= 85) return 'hot';
  if (celsius >= 70) return 'warm';
  return 'normal';
}

// "42s"-style uptime: days and hours, or hours and minutes, or minutes. Zero units are dropped.
export function uptime(seconds) {
  const s = Math.max(0, Math.floor(seconds) || 0);
  const days = Math.floor(s / 86_400);
  const hours = Math.floor((s % 86_400) / 3_600);
  const minutes = Math.floor((s % 3_600) / 60);
  if (days > 0) return hours > 0 ? `${days}d ${hours}h` : `${days}d`;
  if (hours > 0) return minutes > 0 ? `${hours}h ${minutes}m` : `${hours}h`;
  return `${minutes}m`;
}

function oneDecimalTrimmed(value) {
  return value.toFixed(1).replace(/\.0$/, '');
}
