import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleSystem } from '../../public/js/core/mock-data.js';
import {
  buildFooter, buildSystemModel, classifySensor, classifyVolumes, diskSummary, primarySpans,
  primaryTemperatureIndex, volumeMeterLevel,
} from '../../public/js/pages/system-model.js';

const GIB = 1024 * 1024 * 1024;
const TEMP = 'SENSOR_KIND_TEMPERATURE_C';
const FAN = 'SENSOR_KIND_FAN_RPM';

function sensor(label, group, kind = TEMP, value = 50, id = `${label}-${group}`) {
  return { id, label, group, kind, value };
}

function disk(mount, usedGib, totalGib) {
  return { mount, usedBytes: Math.round(usedGib * GIB), totalBytes: Math.round(totalGib * GIB) };
}

function snapshot(overrides = {}) {
  return {
    timestampMs: 1, hostname: 'studio-pc', osName: 'Windows 11', uptimeSecs: 93_600,
    cpuUsagePercent: 20, memoryUsedBytes: 8 * GIB, memoryTotalBytes: 16 * GIB,
    gpuUsagePercent: undefined, gpuMemoryUsedBytes: undefined, gpuMemoryTotalBytes: undefined,
    netRxBytesPerSec: 0, netTxBytesPerSec: 0, sensors: [], disks: [],
    ...overrides,
  };
}

test('sensors are placed in hardware sections by group and label words', () => {
  const cases = [
    ['GPU', 'GPU Core', TEMP, 'GPU'],
    ['RAM', 'RAM temp', TEMP, 'MEMORY'],
    ['Wi-Fi', 'Wi-Fi temp', TEMP, 'NETWORK'],
    ['Other', 'BAT0 in0 16.8 V', 'SENSOR_KIND_VOLTAGE_V', 'BOARD_AND_POWER'],
    ['Storage', 'NVMe Composite', TEMP, 'STORAGE'],
    ['CPU', 'CPU Tctl', TEMP, 'CPU'],
    ['Fans', 'CPU fan 4500 RPM', FAN, 'CPU'],
    ['Intel Core i7-12700H', 'CPU Package', TEMP, 'CPU'],
    ['Intel Core i7-12700H', 'Core #1', TEMP, 'CPU'],
    ['Intel Core i7-12700H', 'CPU Total', 'SENSOR_KIND_PERCENT', 'CPU'],
    ['NVIDIA GeForce RTX 3060', 'GPU Fan', FAN, 'GPU'],
    ['Samsung SSD 980', 'Temperature', TEMP, 'STORAGE'],
    ['Nuvoton NCT6797D', 'Fan #2', FAN, 'COOLING'],
    ['Nuvoton NCT6797D', 'Vcore', 'SENSOR_KIND_VOLTAGE_V', 'BOARD_AND_POWER'],
    ['Sensors', 'ACPI thermal', TEMP, 'BOARD_AND_POWER'],
    ['Intel Wi-Fi 6 AX201', 'Temperature', TEMP, 'NETWORK'],
    ['Generic Memory', 'Memory Used', 'SENSOR_KIND_PERCENT', 'MEMORY'],
    ['Intel Core i7-12700H', 'Core #1', 'SENSOR_KIND_CLOCK_MHZ', 'CPU'],
  ];
  for (const [group, label, kind, expected] of cases) {
    assert.equal(classifySensor({ group, label, kind }), expected, `${group} / ${label}`);
  }
});

test('the header temperature prefers package, then Tctl, then Tdie, then the hottest', () => {
  const sensors = [sensor('Core #1', 'CPU', TEMP, 90), sensor('CPU Tctl', 'CPU', TEMP, 60), sensor('CPU Package', 'CPU', TEMP, 61)];
  assert.equal(primaryTemperatureIndex('CPU', sensors), 2);
  assert.equal(primaryTemperatureIndex('CPU', sensors.slice(0, 2)), 1);
  assert.equal(primaryTemperatureIndex('CPU', [sensor('Core #1', 'CPU', TEMP, 40), sensor('CPU Tdie', 'CPU', TEMP, 41)]), 1);
  assert.equal(primaryTemperatureIndex('CPU', [sensor('Core #1', 'CPU', TEMP, 40), sensor('Core #2', 'CPU', TEMP, 80)]), 1);
});

test('NaN readings, fans and other sections never become a header temperature', () => {
  const sensors = [sensor('Core', 'CPU', TEMP, Number.NaN), sensor('CPU fan', 'CPU', FAN, 1200), sensor('GPU Core', 'GPU', TEMP, 70)];
  assert.equal(primaryTemperatureIndex('CPU', sensors), null);
  assert.equal(primaryTemperatureIndex('CPU', [sensors[0], sensors[1]]), null);
});

test('volumes: pseudo mounts, transient mounts and tiny partitions are hidden, duplicates merge', () => {
  const disks = [
    disk('/', 218.6, 476.4),
    disk('/home', 218.6, 476.4),
    disk('/var', 218.6, 476.4),
    disk('/boot/efi', 0, 0.5),
    disk('/tmp', 1, 10),
    disk('/snap/core/1', 1, 2),
    disk('/var/lib/docker/overlay', 2, 20),
    disk('/media/usb/.mount_x', 1, 5),
    disk('/data', 300, 1000),
  ];
  const view = classifyVolumes(disks);
  assert.deepEqual(view.primary.map((row) => row.volume.value.mount), ['/data', '/']);
  assert.equal(view.primary[1].mergedCount, 2);
  assert.equal(view.hidden.length, 7);
  assert.deepEqual(view.hidden.map((item) => item.index), [1, 2, 3, 4, 5, 6, 7]);
});

test('a real host with many mounts shows one root volume and tucks the rest behind the count', () => {
  const disks = [disk('/', 218.6, 476.4)];
  for (let i = 0; i < 6; i += 1) disks.push(disk(`/mnt/copy${i}`, 218.6, 476.4));
  disks.push(disk('/boot/efi', 0, 0.5), disk('/run/user/1000', 0, 1), disk('/proc', 0, 0));
  const model = buildSystemModel(snapshot({ disks }));
  const storage = model.sections.find((section) => section.id === 'storage');
  assert.equal(storage.title, 'Disk space');
  assert.equal(storage.disk.primary.length, 1);
  assert.equal(storage.disk.primary[0].label, '/');
  assert.equal(storage.disk.primary[0].note, '+6 more mounts');
  assert.equal(storage.disk.count, 10);
  assert.equal(storage.disk.summary.value, '46%');
  assert.equal(storage.disk.summary.caption, '218.6 GiB of 476.4 GiB used');
  assert.equal(model.values['disk.count'], '10');
  assert.equal(model.values['disk.count-hidden'], false);
});

test('the disk summary totals only the primary volumes', () => {
  const view = classifyVolumes([disk('/', 100, 200), disk('/mirror', 100, 200), disk('/data', 300, 400)]);
  const summary = diskSummary(view);
  assert.equal(summary.volumeCount, 2);
  assert.equal(summary.mountCount, 3);
  assert.equal(summary.percent, Math.round(((100 + 300) * 100) / (200 + 400)));
  assert.deepEqual(diskSummary(classifyVolumes([])), { usedBytes: 0, totalBytes: 0, percent: 0, volumeCount: 0, mountCount: 0 });
});

test('volume meters turn warm at 85 percent and hot at 95', () => {
  assert.equal(volumeMeterLevel(84.9), 'normal');
  assert.equal(volumeMeterLevel(85), 'warm');
  assert.equal(volumeMeterLevel(95), 'hot');
});

test('an 8 GiB volume in the sample data is a primary volume with its own meter', () => {
  const model = buildSystemModel(sampleSystem(1));
  const storage = model.sections.find((section) => section.id === 'storage');
  assert.equal(storage.disk.primary.length, 2);
  assert.equal(storage.disk.primary[0].label, 'D:');
  assert.equal(storage.disk.primary[0].meter, 'normal');
});

test('the Other card gets niche sensors, temperatures first and stable within a kind', () => {
  const sensors = [
    sensor('Core #1', 'CPU', TEMP, 40, 'a'),
    sensor('Core #2', 'CPU', TEMP, 80, 'b'),
    sensor('CPU fan', 'CPU', FAN, 1200, 'c'),
    sensor('Core #3', 'CPU', TEMP, 50, 'd'),
    sensor('CPU clock', 'CPU', 'SENSOR_KIND_CLOCK_MHZ', 3600, 'e'),
  ];
  const model = buildSystemModel(snapshot({ sensors }));
  const cpu = model.other.find((group) => group.section === 'CPU');
  assert.deepEqual(cpu.rows.map((row) => row.label), ['Core #1', 'Core #3', 'CPU fan', 'CPU clock']);
  assert.equal(model.sections.find((s) => s.id === 'cpu').temperature.value, '80.0 °C');
});

test('every sensor and disk appears once across the primary cards and the Other card', () => {
  const sensors = [
    sensor('CPU Package', 'CPU', TEMP, 61, 's1'),
    sensor('CPU Power', 'CPU', 'SENSOR_KIND_POWER_W', 48, 's2'),
    sensor('GPU Core', 'GPU', TEMP, 54, 's3'),
    sensor('GPU Fan', 'GPU', FAN, 900, 's4'),
    sensor('NVMe Composite', 'Storage', TEMP, 41, 's5'),
    sensor('NVMe Sensor 1', 'Storage', TEMP, 44, 's6'),
    sensor('Board', 'Mobo', TEMP, 33, 's7'),
  ];
  const disks = [disk('/', 100, 500), disk('/data', 10, 20)];
  const model = buildSystemModel(snapshot({ sensors, disks }));
  const otherRows = model.other.reduce((sum, group) => sum + group.rows.length, 0);
  const headerTemps = model.sections.filter((section) => section.temperature).length;
  assert.equal(otherRows + headerTemps, sensors.length);
  assert.equal(model.values['other.count'], String(otherRows));
});

test('with no disks the storage temperature moves to the Other card', () => {
  const sensors = [sensor('NVMe Composite', 'Storage', TEMP, 41, 's5')];
  const model = buildSystemModel(snapshot({ sensors, disks: [] }));
  assert.equal(model.sections.some((section) => section.id === 'storage'), false);
  assert.deepEqual(model.other.map((group) => group.section), ['STORAGE']);
});

test('the GPU card is hidden without GPU data and shows load and VRAM when present', () => {
  assert.equal(buildSystemModel(snapshot()).sections.some((section) => section.id === 'gpu'), false);
  const gpu = buildSystemModel(snapshot({ gpuUsagePercent: 40, gpuMemoryUsedBytes: 2 * GIB, gpuMemoryTotalBytes: 8 * GIB }))
    .sections.find((section) => section.id === 'gpu');
  assert.equal(gpu.headline.value, '40%');
  assert.equal(gpu.headline.fill, 0.4);
  assert.equal(gpu.rows[0].label, 'VRAM');
  assert.equal(gpu.rows[0].value, '2.0 GiB of 8.0 GiB');
});

test('the memory card is hidden when the total is unknown', () => {
  const model = buildSystemModel(snapshot({ memoryTotalBytes: 0 }));
  assert.equal(model.sections.some((section) => section.id === 'memory'), false);
});

test('the network card shows download and upload rates', () => {
  const network = buildSystemModel(snapshot({ netRxBytesPerSec: 185_000, netTxBytesPerSec: 24_000 }))
    .sections.find((section) => section.id === 'network');
  assert.deepEqual(network.rows.map((row) => [row.label, row.value]), [['Down', '185 KB/s'], ['Up', '24 KB/s']]);
});

test('a temperature reading at 70 and 85 gets the warm and danger tones', () => {
  const model = buildSystemModel(snapshot({ sensors: [sensor('CPU Package', 'CPU', TEMP, 85, 'x')] }));
  assert.equal(model.values['cpu.temp-level'], 'danger');
  const warm = buildSystemModel(snapshot({ sensors: [sensor('CPU Package', 'CPU', TEMP, 70, 'x')] }));
  assert.equal(warm.values['cpu.temp-level'], 'warn');
});

test('the primary spans put the CPU beside the GPU and fill the rest of the row', () => {
  assert.deepEqual(primarySpans(['CPU', 'GPU', 'MEMORY', 'STORAGE', 'NETWORK'], 2), [1, 1, 1, 1, 1]);
  assert.deepEqual(primarySpans(['CPU', 'MEMORY'], 2), [2, 1]);
  assert.deepEqual(primarySpans(['CPU', 'MEMORY', 'STORAGE'], 2), [1, 1, 1]);
  assert.deepEqual(primarySpans(['CPU', 'MEMORY'], 3), [3, 1]);
  assert.deepEqual(primarySpans(['CPU', 'MEMORY'], 1), [1, 1]);
  assert.deepEqual(primarySpans([], 2), []);
});

test('the footer joins the host, the system and the uptime and drops blank parts', () => {
  assert.equal(buildFooter('studio-pc', 'Windows 11', 93_600), 'studio-pc · Windows 11 · Up 1d 2h');
  assert.equal(buildFooter('', '  ', 60), 'Up 1m');
  assert.equal(buildFooter(' deck ', '', 3_600), 'deck · Up 1h');
});

test('the structure stays the same for new values and changes for a new disk', () => {
  const first = buildSystemModel(sampleSystem(1));
  const later = sampleSystem(2);
  later.cpuUsagePercent = 90;
  later.sensors[0] = { ...later.sensors[0], value: 79 };
  const second = buildSystemModel(later);
  assert.equal(first.structure, second.structure);
  assert.notEqual(first.values['cpu.headline'], second.values['cpu.headline']);

  const grown = sampleSystem(3);
  grown.disks.push({ mount: 'E:', totalBytes: 500 * GIB, usedBytes: 20 * GIB });
  assert.notEqual(first.structure, buildSystemModel(grown).structure);
});

test('an empty snapshot has no cards and no Other card', () => {
  const model = buildSystemModel(snapshot());
  assert.deepEqual(model.sections.map((section) => section.id), ['cpu', 'memory', 'network']);
  assert.deepEqual(model.other, []);
  assert.equal(model.hasTemperatureSensors, false);
});
