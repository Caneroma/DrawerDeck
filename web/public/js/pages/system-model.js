// The System page as data, ported from the Android SystemSections rules. buildSystemModel gives:
//   sections  the primary cards in display order (CPU, GPU, Memory, Storage, Network)
//   other     secondary sensors grouped by hardware section, for the collapsed Other card
//   structure a string that changes only when the layout must be rebuilt
//   values    every changing text, width and level, keyed by slot (see usage-dom.js)
import {
  bytesGiB, memoryPercent, rate, sensorValue, temperatureLevel, uptime,
} from './system-format.js';
import { systemText } from './system-text.js';

export const HARDWARE_SECTIONS = Object.freeze(['CPU', 'GPU', 'MEMORY', 'STORAGE', 'NETWORK', 'COOLING', 'BOARD_AND_POWER']);
const PRIMARY_ORDER = Object.freeze(['CPU', 'GPU', 'MEMORY', 'STORAGE', 'NETWORK']);
const HEADER_TEMPERATURE_SECTIONS = Object.freeze(['CPU', 'GPU', 'STORAGE']);
const CPU_PRIMARY_KEYWORDS = Object.freeze(['package', 'tctl', 'tdie']);
const CPU_FULL_WIDTH_BELOW = 3;
const ONE_GIB = 1024 * 1024 * 1024;
const WARM_METER = 85;
const HOT_METER = 95;
const PSEUDO_MOUNTS = Object.freeze(['/tmp', '/run', '/snap', '/var/lib/docker', '/var/lib/containers', '/dev', '/sys', '/proc']);
const TRANSIENT_MOUNT = '/.mount_';

const GPU_WORDS = Object.freeze(['gpu', 'nvidia', 'geforce', 'radeon', 'amdgpu', 'rtx', 'gtx', 'quadro', 'arc a']);
const CPU_WORDS = Object.freeze(['cpu', 'core #', 'core i', 'ryzen', 'package', 'tctl', 'tdie', 'tccd', 'ccd', 'processor', 'xeon']);
const MEMORY_WORDS = Object.freeze(['ram', 'dimm', 'dram', 'memory']);
const STORAGE_WORDS = Object.freeze(['nvme', 'ssd', 'hdd', 'drive', 'storage', 'composite', 'disk']);
const NETWORK_WORDS = Object.freeze(['wi-fi', 'wifi', 'wlan', 'iwlwifi', 'ethernet', 'network', 'nic']);

const KIND_RANK = Object.freeze({
  SENSOR_KIND_TEMPERATURE_C: 0,
  SENSOR_KIND_FAN_RPM: 1,
  SENSOR_KIND_CLOCK_MHZ: 2,
  SENSOR_KIND_POWER_W: 3,
  SENSOR_KIND_PERCENT: 4,
  SENSOR_KIND_VOLTAGE_V: 5,
});

// The hardware group of one sensor, from its group and label text. Fans go by the CPU or GPU word.
export function classifySensor(sensor) {
  const text = `${sensor.group ?? ''} ${sensor.label ?? ''}`.toLowerCase();
  if (sensor.kind === 'SENSOR_KIND_FAN_RPM') {
    if (text.includes('cpu')) return 'CPU';
    if (text.includes('gpu')) return 'GPU';
    return 'COOLING';
  }
  if (containsAny(text, GPU_WORDS)) return 'GPU';
  if (containsAny(text, CPU_WORDS)) return 'CPU';
  if (containsAny(text, MEMORY_WORDS)) return 'MEMORY';
  if (containsAny(text, STORAGE_WORDS)) return 'STORAGE';
  if (containsAny(text, NETWORK_WORDS)) return 'NETWORK';
  return 'BOARD_AND_POWER';
}

// Index of the temperature a section header shows, or null. CPU prefers package, Tctl or Tdie;
// otherwise the hottest finite temperature of the section wins, and the first one wins a tie.
export function primaryTemperatureIndex(section, sensors, sectionOf = sensors.map(classifySensor)) {
  const candidates = [];
  sensors.forEach((sensor, index) => {
    if (sectionOf[index] === section && sensor.kind === 'SENSOR_KIND_TEMPERATURE_C' && Number.isFinite(sensor.value)) {
      candidates.push(index);
    }
  });
  if (section === 'CPU') {
    for (const keyword of CPU_PRIMARY_KEYWORDS) {
      const hit = candidates.find((index) => String(sensors[index].label).toLowerCase().includes(keyword));
      if (hit !== undefined) return hit;
    }
  }
  let best = null;
  for (const index of candidates) {
    if (best === null || sensors[index].value > sensors[best].value) best = index;
  }
  return best;
}

// Splits the mounts into the volumes shown in the main view and the ones that move to the hidden
// list. Pseudo and transient mounts and volumes under 1 GiB are hidden. Volumes with the same
// total and used bytes are one filesystem: the shortest mount path is shown and the rest merge.
export function classifyVolumes(disks) {
  const hidden = [];
  const kept = [];
  disks.forEach((disk, index) => {
    const volume = { index, value: disk };
    if (isPseudoMount(disk.mount) || disk.totalBytes < ONE_GIB) hidden.push(volume);
    else kept.push(volume);
  });
  const groups = new Map();
  for (const volume of kept) {
    const key = `${volume.value.totalBytes}:${volume.value.usedBytes}`;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(volume);
  }
  const primary = [];
  for (const members of groups.values()) {
    const representative = members.reduce((best, item) => (String(item.value.mount).length < String(best.value.mount).length ? item : best));
    for (const member of members) if (member !== representative) hidden.push(member);
    primary.push({ volume: representative, mergedCount: members.length - 1 });
  }
  primary.sort((a, b) => b.volume.value.totalBytes - a.volume.value.totalBytes);
  hidden.sort((a, b) => a.index - b.index);
  return { primary, hidden };
}

// Colour band of a storage meter as the Android names it: normal, warm (85 percent) or hot (95).
export function volumeMeterLevel(percent) {
  if (!Number.isFinite(percent)) return 'normal';
  if (percent >= HOT_METER) return 'hot';
  if (percent >= WARM_METER) return 'warm';
  return 'normal';
}

// Width of each primary section in columns, in display order. With one column each section takes
// it. With two or more, a CPU with no GPU spans the row while fewer than three sections show.
export function primarySpans(sections, columns) {
  if (columns <= 1) return sections.map(() => 1);
  const hasGpu = sections.includes('GPU');
  const cpuSpansRow = !hasGpu && sections.length < CPU_FULL_WIDTH_BELOW;
  return sections.map((section) => (section === 'CPU' && cpuSpansRow ? columns : 1));
}

export function diskSummary(volumes) {
  const primary = volumes.primary;
  const used = primary.reduce((sum, row) => sum + row.volume.value.usedBytes, 0);
  const total = primary.reduce((sum, row) => sum + row.volume.value.totalBytes, 0);
  return {
    usedBytes: used,
    totalBytes: total,
    percent: memoryPercent(used, total),
    volumeCount: primary.length,
    mountCount: primary.length + volumes.hidden.length,
  };
}

export function buildFooter(hostname, osName, uptimeSecs) {
  const parts = [String(hostname ?? '').trim(), String(osName ?? '').trim(), `Up ${uptime(uptimeSecs)}`].filter((part) => part !== '');
  return parts.join(' · ');
}

// Builds the page model from a snapshot. Every sensor and disk appears once across the primary
// cards and the Other card.
export function buildSystemModel(snapshot) {
  const sensors = snapshot.sensors ?? [];
  const disks = snapshot.disks ?? [];
  const sectionOf = sensors.map(classifySensor);
  const headerSections = disks.length === 0 ? HEADER_TEMPERATURE_SECTIONS.filter((s) => s !== 'STORAGE') : HEADER_TEMPERATURE_SECTIONS;
  const headerIndex = new Map(headerSections.map((section) => [section, primaryTemperatureIndex(section, sensors, sectionOf)]));
  const consumed = new Set([...headerIndex.values()].filter((index) => index !== null));
  const header = (section) => {
    const index = headerIndex.get(section);
    return index === undefined || index === null ? null : temperatureOf(sensors[index]);
  };
  const volumes = classifyVolumes(disks);

  const built = {
    CPU: cpuSection(snapshot, header('CPU')),
    GPU: gpuSection(snapshot, header('GPU')),
    MEMORY: memorySection(snapshot),
    STORAGE: storageSection(volumes, header('STORAGE')),
    NETWORK: networkSection(snapshot),
  };
  const sections = PRIMARY_ORDER.map((id) => built[id]).filter(hasContent);

  const other = HARDWARE_SECTIONS.map((section) => {
    const rows = sensors
      .map((sensor, index) => ({ sensor, index }))
      .filter(({ index }) => !consumed.has(index) && sectionOf[index] === section)
      .sort((a, b) => kindRank(a.sensor.kind) - kindRank(b.sensor.kind))
      .map(({ sensor }) => sensorRow(sensor));
    return rows.length > 0 ? { section, title: systemText.titles[section], rows } : null;
  }).filter((group) => group !== null);

  const footer = buildFooter(snapshot.hostname, snapshot.osName, snapshot.uptimeSecs);
  const hasTemperatureSensors = sensors.some((sensor) => sensor.kind === 'SENSOR_KIND_TEMPERATURE_C');
  return assemble({ sections, other, footer, hasTemperatureSensors });
}

// The structure is what decides whether the DOM is rebuilt. The values are written into the
// existing nodes, so the same slot names are used for every snapshot with the same structure.
function assemble({ sections, other, footer, hasTemperatureSensors }) {
  const values = { footer };
  const structureSections = sections.map((section) => {
    const k = section.key;
    values[`${k}.headline`] = section.headline?.value ?? '';
    values[`${k}.caption`] = section.headline?.caption ?? '';
    if (section.headline?.fill !== undefined) values[`${k}.fill`] = section.headline.fill;
    if (section.temperature) {
      values[`${k}.temp`] = section.temperature.value;
      values[`${k}.temp-level`] = section.temperature.level;
    }
    section.rows.forEach((row, i) => {
      values[`${k}.r${i}.value`] = row.value;
      values[`${k}.r${i}.level`] = row.level ?? 'normal';
      values[`${k}.r${i}.note`] = row.note ?? '';
      values[`${k}.r${i}.note-hidden`] = !row.note;
      if (row.fill !== undefined) {
        values[`${k}.r${i}.fill`] = row.fill;
        values[`${k}.r${i}.meter`] = row.meter ?? 'normal';
      }
    });
    if (section.disk) {
      const d = section.disk;
      values['disk.value'] = d.summary.value;
      values['disk.caption'] = d.summary.caption;
      values['disk.fill'] = d.summary.fill;
      values['disk.meter'] = d.summary.meter;
      values['disk.count'] = String(d.count);
      values['disk.count-hidden'] = d.count <= 1;
      d.primary.forEach((row, i) => {
        values[`disk.p${i}.value`] = row.value;
        values[`disk.p${i}.fill`] = row.fill;
        values[`disk.p${i}.meter`] = row.meter;
        values[`disk.p${i}.note`] = row.note ?? '';
        values[`disk.p${i}.note-hidden`] = !row.note;
      });
      d.hidden.forEach((row, i) => {
        values[`disk.h${i}.value`] = row.value;
      });
    }
    return {
      id: section.id,
      key: k,
      title: section.title,
      headline: Boolean(section.headline),
      fill: section.headline?.fill !== undefined,
      temp: Boolean(section.temperature),
      rows: section.rows.map((row) => [row.label, row.fill !== undefined]),
      disk: section.disk ? {
        count: section.disk.count,
        primary: section.disk.primary.map((row) => row.label),
        hidden: section.disk.hidden.map((row) => row.label),
        hasVolumes: section.disk.summary !== null,
      } : null,
    };
  });
  const otherCount = other.reduce((sum, group) => sum + group.rows.length, 0);
  values['other.count'] = String(otherCount);
  other.forEach((group, g) => {
    group.rows.forEach((row, i) => {
      values[`other.g${g}.r${i}.value`] = row.value;
      values[`other.g${g}.r${i}.level`] = row.level ?? 'normal';
    });
  });
  const structure = JSON.stringify({
    sections: structureSections,
    other: other.map((group) => ({ section: group.section, title: group.title, rows: group.rows.map((row) => row.label) })),
    hasTemperatureSensors,
  });
  return {
    sections,
    other,
    footer,
    hasTemperatureSensors,
    structure,
    values,
  };
}

function cpuSection(snapshot, temperature) {
  const load = cpuPercent(snapshot);
  return {
    id: 'cpu', key: 'cpu', section: 'CPU', title: systemText.titles.CPU,
    headline: { value: `${Math.round(load)}%`, caption: systemText.loadCaption },
    temperature,
    rows: [],
    disk: null,
  };
}

function gpuSection(snapshot, temperature) {
  const hasLoad = snapshot.gpuUsagePercent !== undefined && snapshot.gpuUsagePercent !== null && Number.isFinite(snapshot.gpuUsagePercent);
  const load = hasLoad ? Math.min(100, Math.max(0, snapshot.gpuUsagePercent)) : null;
  const rows = [];
  const hasVram = snapshot.gpuMemoryUsedBytes !== undefined && snapshot.gpuMemoryUsedBytes !== null
    && snapshot.gpuMemoryTotalBytes !== undefined && snapshot.gpuMemoryTotalBytes !== null && snapshot.gpuMemoryTotalBytes > 0;
  if (hasVram) {
    const used = snapshot.gpuMemoryUsedBytes;
    const total = snapshot.gpuMemoryTotalBytes;
    const percent = memoryPercent(used, total);
    rows.push({ label: 'VRAM', value: usedOfTotal(used, total), fill: percent / 100, meter: meterOf(percent) });
  }
  return {
    id: 'gpu', key: 'gpu', section: 'GPU', title: systemText.titles.GPU,
    headline: load === null ? null : { value: `${Math.round(load)}%`, caption: systemText.loadCaption, fill: load / 100 },
    temperature,
    rows,
    disk: null,
  };
}

function memorySection(snapshot) {
  const total = snapshot.memoryTotalBytes;
  const used = snapshot.memoryUsedBytes;
  const headline = total > 0
    ? (() => {
      const percent = memoryPercent(used, total);
      return { value: `${percent}%`, caption: `${usedOfTotal(used, total)} ${systemText.usedSuffix}`, fill: percent / 100 };
    })()
    : null;
  return { id: 'memory', key: 'memory', section: 'MEMORY', title: systemText.titles.MEMORY, headline, temperature: null, rows: [], disk: null };
}

function storageSection(volumes, temperature) {
  const hasDisks = volumes.primary.length > 0 || volumes.hidden.length > 0;
  if (!hasDisks) {
    return { id: 'storage', key: 'storage', section: 'STORAGE', title: systemText.titles.STORAGE, headline: null, temperature, rows: [], disk: null };
  }
  const summary = diskSummary(volumes);
  return {
    id: 'storage',
    key: 'storage',
    section: 'STORAGE',
    title: systemText.diskSpace,
    headline: null,
    temperature,
    rows: [],
    disk: {
      summary: {
        value: `${summary.percent}%`,
        caption: `${bytesGiB(summary.usedBytes)} of ${bytesGiB(summary.totalBytes)} ${systemText.usedSuffix}`,
        fill: summary.percent / 100,
        meter: meterOf(summary.percent),
      },
      count: summary.mountCount,
      primary: volumes.primary.map(primaryVolumeRow),
      hidden: volumes.hidden.map((volume) => ({
        label: String(volume.value.mount || 'Disk'),
        value: usedOfTotal(volume.value.usedBytes, volume.value.totalBytes),
      })),
    },
  };
}

function primaryVolumeRow({ volume, mergedCount }) {
  const disk = volume.value;
  const percent = memoryPercent(disk.usedBytes, disk.totalBytes);
  return {
    label: String(disk.mount || 'Disk'),
    value: usedOfTotal(disk.usedBytes, disk.totalBytes),
    fill: percent / 100,
    meter: meterOf(percent),
    note: mergedNote(mergedCount),
  };
}

function networkSection(snapshot) {
  return {
    id: 'network', key: 'network', section: 'NETWORK', title: systemText.titles.NETWORK, headline: null, temperature: null,
    rows: [
      { label: 'Down', value: rate(snapshot.netRxBytesPerSec) },
      { label: 'Up', value: rate(snapshot.netTxBytesPerSec) },
    ],
    disk: null,
  };
}

function hasContent(section) {
  return Boolean(section.headline || section.temperature || section.rows.length > 0 || section.disk);
}

function sensorRow(sensor) {
  const row = {
    label: String(sensor.label || sensor.id || 'Sensor'),
    value: sensorValue(sensor),
  };
  if (sensor.kind === 'SENSOR_KIND_TEMPERATURE_C') row.level = toneOfTemperature(temperatureLevel(sensor.value));
  return row;
}

function temperatureOf(sensor) {
  return {
    sensorId: sensor.id,
    value: sensorValue(sensor),
    level: toneOfTemperature(temperatureLevel(sensor.value)),
  };
}

// Maps the Android names to the stylesheet names: normal, warn and danger.
export function toneOfTemperature(level) {
  if (level === 'hot') return 'danger';
  if (level === 'warm') return 'warn';
  return 'normal';
}

function meterOf(percent) {
  return toneOfTemperature(volumeMeterLevel(percent));
}

function mergedNote(count) {
  if (count === 0) return null;
  if (count === 1) return '+1 more mount';
  return `+${count} more mounts`;
}

function usedOfTotal(used, total) {
  return `${bytesGiB(used)} of ${bytesGiB(total)}`;
}

function cpuPercent(snapshot) {
  const value = snapshot.cpuUsagePercent;
  return Number.isFinite(value) ? Math.min(100, Math.max(0, value)) : 0;
}

function kindRank(kind) {
  return KIND_RANK[kind] ?? 6;
}

function containsAny(text, words) {
  return words.some((word) => text.includes(word));
}

function isPseudoMount(mount) {
  const value = String(mount ?? '');
  return value.includes(TRANSIENT_MOUNT) || PSEUDO_MOUNTS.some((path) => value === path || value.startsWith(`${path}/`));
}
