import { test } from 'node:test';
import assert from 'node:assert/strict';
import { bytesGiB, memoryPercent, rate, sensorUnit, sensorValue, temperatureLevel, uptime } from '../../public/js/pages/system-format.js';

const GIB = 1024 * 1024 * 1024;

test('GiB values clamp at zero and show one decimal', () => {
  assert.equal(bytesGiB(0), '0.0 GiB');
  assert.equal(bytesGiB(-1), '0.0 GiB');
  assert.equal(bytesGiB(512 * 1024 * 1024), '0.5 GiB');
  assert.equal(bytesGiB(GIB), '1.0 GiB');
  assert.equal(bytesGiB(9.5 * GIB), '9.5 GiB');
});

test('memory percent handles zero totals, negatives and clamps to 0 to 100', () => {
  assert.equal(memoryPercent(100, 0), 0);
  assert.equal(memoryPercent(100, -5), 0);
  assert.equal(memoryPercent(-100, 1000), 0);
  assert.equal(memoryPercent(500, 1000), 50);
  assert.equal(memoryPercent(1, 3), 33);
  assert.equal(memoryPercent(2, 3), 67);
  assert.equal(memoryPercent(1500, 1000), 100);
});

test('rates use decimal units and switch at each boundary', () => {
  assert.equal(rate(0), '0 B/s');
  assert.equal(rate(-10), '0 B/s');
  assert.equal(rate(Number.NaN), '0 B/s');
  assert.equal(rate(Number.POSITIVE_INFINITY), '0 B/s');
  assert.equal(rate(500), '500 B/s');
  assert.equal(rate(999), '999 B/s');
  assert.equal(rate(1_000), '1 KB/s');
  assert.equal(rate(1_500), '1.5 KB/s');
  assert.equal(rate(640_000), '640 KB/s');
  assert.equal(rate(999_000), '999 KB/s');
  assert.equal(rate(1_000_000), '1 MB/s');
  assert.equal(rate(1_234_567), '1.2 MB/s');
  assert.equal(rate(999_900_000), '999.9 MB/s');
  assert.equal(rate(1_000_000_000), '1 GB/s');
  assert.equal(rate(1_500_000_000), '1.5 GB/s');
});

test('sensor units map known kinds and are empty otherwise', () => {
  assert.equal(sensorUnit('SENSOR_KIND_TEMPERATURE_C'), '°C');
  assert.equal(sensorUnit('SENSOR_KIND_FAN_RPM'), 'RPM');
  assert.equal(sensorUnit('SENSOR_KIND_POWER_W'), 'W');
  assert.equal(sensorUnit('SENSOR_KIND_PERCENT'), '%');
  assert.equal(sensorUnit('SENSOR_KIND_VOLTAGE_V'), 'V');
  assert.equal(sensorUnit('SENSOR_KIND_CLOCK_MHZ'), 'MHz');
  assert.equal(sensorUnit('SENSOR_KIND_UNSPECIFIED'), '');
});

test('sensor values format by kind and show a dash for values that are not numbers', () => {
  const s = (kind, value) => sensorValue({ kind, value });
  assert.equal(s('SENSOR_KIND_TEMPERATURE_C', 55.5), '55.5 °C');
  assert.equal(s('SENSOR_KIND_TEMPERATURE_C', 55), '55.0 °C');
  assert.equal(s('SENSOR_KIND_POWER_W', 120.5), '120.5 W');
  assert.equal(s('SENSOR_KIND_PERCENT', 33), '33.0 %');
  assert.equal(s('SENSOR_KIND_VOLTAGE_V', 1.2), '1.2 V');
  assert.equal(s('SENSOR_KIND_FAN_RPM', 1200.4), '1200 RPM');
  assert.equal(s('SENSOR_KIND_CLOCK_MHZ', 3600), '3600 MHz');
  assert.equal(s('SENSOR_KIND_UNSPECIFIED', 12.34), '12.3');
  assert.equal(s('SENSOR_KIND_UNSPECIFIED', 12), '12');
  assert.equal(s('SENSOR_KIND_TEMPERATURE_C', Number.NaN), '—');
  assert.equal(s('SENSOR_KIND_TEMPERATURE_C', Number.POSITIVE_INFINITY), '—');
});

test('temperature bands change at 70 and 85 and treat bad readings as normal', () => {
  assert.equal(temperatureLevel(69.9), 'normal');
  assert.equal(temperatureLevel(70), 'warm');
  assert.equal(temperatureLevel(84.9), 'warm');
  assert.equal(temperatureLevel(85), 'hot');
  assert.equal(temperatureLevel(99), 'hot');
  assert.equal(temperatureLevel(Number.NaN), 'normal');
  assert.equal(temperatureLevel(Number.NEGATIVE_INFINITY), 'normal');
  assert.equal(temperatureLevel(-0.1), 'normal');
});

test('uptime shows days, hours and minutes and drops zero units', () => {
  assert.equal(uptime(0), '0m');
  assert.equal(uptime(-20), '0m');
  assert.equal(uptime(59), '0m');
  assert.equal(uptime(60), '1m');
  assert.equal(uptime(3_599), '59m');
  assert.equal(uptime(3_600), '1h');
  assert.equal(uptime(3_660), '1h 1m');
  assert.equal(uptime(86_399), '23h 59m');
  assert.equal(uptime(86_400), '1d');
  assert.equal(uptime(86_400 + 3_600), '1d 1h');
  assert.equal(uptime(3 * 86_400 + 59 * 60), '3d');
  assert.equal(uptime(10 * 86_400), '10d');
});
