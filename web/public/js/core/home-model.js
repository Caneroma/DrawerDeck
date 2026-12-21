// Pure model for the grouped remote home. Mirror of the Android HomeModel rules: groups from
// the PC page layout, the monitor readings, the first macro keys and the media transport state.
// No DOM here. Tested in web/test/core/home-model.test.js.

import { DEFAULT_LAYOUT } from './layout.js';
import { macroSections } from '../pages/macros-sections.js';
import { mediaScreenFor, isPlaying, titleText } from '../pages/media-state.js';
import { classifySensor, primaryTemperatureIndex, toneOfTemperature } from '../pages/system-model.js';
import { sensorValue, temperatureLevel } from '../pages/system-format.js';

export const HOME_GROUPS = Object.freeze([
  Object.freeze({ id: 'monitor', title: 'Monitor', pages: Object.freeze(['usage', 'system']) }),
  Object.freeze({ id: 'buttons', title: 'Buttons', pages: Object.freeze(['macros']) }),
  Object.freeze({ id: 'media', title: 'Media', pages: Object.freeze(['media']) }),
  Object.freeze({ id: 'input', title: 'Input', pages: Object.freeze(['keyboard', 'touchpad']) }),
]);

export const HOME_MACRO_LIMIT = 4;
export const EMPTY_READING = '--';

const HOME_STREAMS = Object.freeze(['system', 'macros', 'media']);

function pageIdOf(entry) {
  return typeof entry === 'string' ? entry : entry?.id;
}

function isEnabledPage(entry) {
  return typeof entry === 'string' ? true : entry?.enabled === true;
}

/**
 * The groups the home shows, in the order of their first enabled page in the PC layout.
 * Disabled pages drop out, pages inside a group keep the layout order, and a group with no
 * enabled page is hidden. A missing layout uses the default pages; an empty layout gives [].
 */
export function homeGroups(pages) {
  const source = Array.isArray(pages) ? pages : pages === undefined || pages === null ? DEFAULT_LAYOUT : [];
  const enabledIndex = new Map();
  const ordered = [];
  for (const entry of source) {
    if (!isEnabledPage(entry)) continue;
    const id = pageIdOf(entry);
    if (typeof id !== 'string' || enabledIndex.has(id)) continue;
    enabledIndex.set(id, ordered.length);
    ordered.push(id);
  }
  const groups = [];
  for (const definition of HOME_GROUPS) {
    const members = definition.pages
      .filter((id) => enabledIndex.has(id))
      .sort((a, b) => enabledIndex.get(a) - enabledIndex.get(b));
    if (members.length === 0) continue;
    groups.push({
      id: definition.id,
      title: definition.title,
      pages: members,
      firstIndex: enabledIndex.get(members[0]),
    });
  }
  return groups
    .sort((a, b) => a.firstIndex - b.firstIndex)
    .map(({ id, title, pages: members }) => ({ id, title, pages: members }));
}

/** The stream keys the home watches while it is the active destination. */
export function homeStreams() {
  return [...HOME_STREAMS];
}

/** The group a page belongs to, or null when the page is not shown. */
export function groupForPage(groups, pageId) {
  return (groups ?? []).find((group) => group.pages.includes(pageId)) ?? null;
}

/** Whether a group opens with the group title and a segment switcher (Monitor, Input). */
export function usesGroupTitle(group) {
  const definition = HOME_GROUPS.find((item) => item.id === group?.id);
  return Boolean(definition && definition.pages.length > 1);
}

/**
 * What the opened group header shows for a page: the group title for two-page groups,
 * null for single-page groups (the view uses the page title), and the segments in layout order.
 */
export function groupHeader(groups, pageId) {
  const group = groupForPage(groups, pageId);
  if (!group) return null;
  return {
    groupId: group.id,
    title: usesGroupTitle(group) ? group.title : null,
    pages: [...group.pages],
    selected: pageId,
    showSegments: group.pages.length > 1,
  };
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/** The two Monitor chips from the system snapshot, or dashes before the first snapshot. */
export function monitorCard(system) {
  if (!system) {
    return {
      cpu: { text: EMPTY_READING, fill: 0, level: 'normal' },
      gpu: { text: EMPTY_READING, fill: 0, level: 'normal' },
      fan: null,
    };
  }
  const cpuLoad = Number.isFinite(system.cpuUsagePercent)
    ? clamp(system.cpuUsagePercent, 0, 100)
    : 0;
  const sensors = Array.isArray(system.sensors) ? system.sensors : [];
  const sectionOf = sensors.map(classifySensor);
  const gpuIndex = primaryTemperatureIndex('GPU', sensors, sectionOf);
  const gpuSensor = gpuIndex === null || gpuIndex === undefined ? null : sensors[gpuIndex];
  const gpuTemp = gpuSensor && Number.isFinite(gpuSensor.value) ? gpuSensor.value : null;
  const fanSensor = sensors.find(
    (sensor, index) => sectionOf[index] === 'GPU' && sensor.kind === 'SENSOR_KIND_FAN_RPM' && Number.isFinite(sensor.value),
  );
  return {
    cpu: { text: `${Math.round(cpuLoad)}%`, fill: cpuLoad / 100, level: 'normal' },
    gpu: {
      text: gpuSensor && gpuTemp !== null ? sensorValue(gpuSensor) : EMPTY_READING,
      fill: gpuTemp === null ? 0 : clamp(gpuTemp, 0, 100) / 100,
      level: gpuTemp === null ? 'normal' : toneOfTemperature(temperatureLevel(gpuTemp)),
    },
    fan: fanSensor
      ? { text: sensorValue(fanSensor), valueRpm: Math.round(fanSensor.value) }
      : null,
  };
}

/** The Buttons card: the first four macro keys in the Macros page section order. */
export function buttonsCard(catalog) {
  const macros = Array.isArray(catalog?.macros) ? catalog.macros : [];
  const ordered = macroSections(macros).flatMap((section) => section.macros);
  const count = macros.length;
  return {
    count,
    caption: count === 0 ? '' : count === 1 ? '1 macro' : `${count} macros`,
    keys: ordered.slice(0, HOME_MACRO_LIMIT),
  };
}

/** The Media card caption and transport buttons, with the Media page's enabled rules. */
export function mediaCard(media, connection) {
  const screen = mediaScreenFor(media);
  const track = screen.kind === 'track';
  const ready = connection === 'ready';
  const canControl = track && media.canControl === true;
  return {
    caption: track ? titleText(media.title) : 'Nothing playing',
    playing: track && isPlaying(media),
    controls: {
      previous: ready && canControl && media.canPrevious === true,
      play: ready && canControl,
      next: ready && canControl && media.canNext === true,
    },
  };
}
