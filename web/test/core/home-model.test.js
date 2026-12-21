import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DEFAULT_LAYOUT } from '../../public/js/core/layout.js';
import { sampleMacros, sampleMedia, sampleSystem } from '../../public/js/core/mock-data.js';
import {
  HOME_GROUPS,
  homeGroups,
  homeStreams,
  groupForPage,
  groupHeader,
  monitorCard,
  buttonsCard,
  mediaCard,
} from '../../public/js/core/home-model.js';

const layout = (...entries) => entries.map(([id, enabled = true]) => ({ id, enabled }));

test('the four fixed groups have their membership and titles', () => {
  assert.deepEqual(
    HOME_GROUPS.map(({ id, title, pages }) => [id, title, [...pages]]),
    [
      ['monitor', 'Monitor', ['usage', 'system']],
      ['buttons', 'Buttons', ['macros']],
      ['media', 'Media', ['media']],
      ['input', 'Input', ['keyboard', 'touchpad']],
    ],
  );
  const groups = homeGroups(DEFAULT_LAYOUT);
  assert.deepEqual(
    groups.map(({ id, title, pages }) => [id, title, pages]),
    [
      ['monitor', 'Monitor', ['usage', 'system']],
      ['buttons', 'Buttons', ['macros']],
      ['media', 'Media', ['media']],
      ['input', 'Input', ['keyboard', 'touchpad']],
    ],
  );
});

test('group order follows the first enabled page and pages keep the layout order', () => {
  const groups = homeGroups(layout(
    ['media'],
    ['touchpad'],
    ['system'],
    ['usage'],
    ['macros', false],
    ['keyboard', false],
  ));
  assert.deepEqual(
    groups.map(({ id, pages }) => [id, pages]),
    [
      ['media', ['media']],
      ['input', ['touchpad']],
      ['monitor', ['system', 'usage']],
    ],
  );
});

test('disabled pages drop out and a group with no enabled page is hidden', () => {
  const groups = homeGroups(layout(
    ['usage', false],
    ['system'],
    ['macros', false],
    ['media', false],
    ['keyboard'],
    ['touchpad'],
  ));
  assert.deepEqual(
    groups.map(({ id, pages }) => [id, pages]),
    [
      ['monitor', ['system']],
      ['input', ['keyboard', 'touchpad']],
    ],
  );
});

test('an empty layout has no groups and a missing layout falls back to the default pages', () => {
  assert.deepEqual(homeGroups([]), []);
  assert.equal(homeGroups(null).length, 4);
  assert.equal(homeGroups(undefined).length, 4);
});

test('home streams are the system, macros and media streams', () => {
  assert.deepEqual(homeStreams(), ['system', 'macros', 'media']);
});

test('a page resolves to its group and the header says whether it uses segments', () => {
  const groups = homeGroups(DEFAULT_LAYOUT);
  assert.equal(groupForPage(groups, 'usage').id, 'monitor');
  assert.equal(groupForPage(groups, 'macros').id, 'buttons');
  assert.equal(groupForPage(groups, 'nope'), null);
  assert.deepEqual(groupHeader(groups, 'system'), {
    groupId: 'monitor',
    title: 'Monitor',
    pages: ['usage', 'system'],
    selected: 'system',
    showSegments: true,
  });
  assert.deepEqual(groupHeader(groups, 'macros'), {
    groupId: 'buttons',
    title: null,
    pages: ['macros'],
    selected: 'macros',
    showSegments: false,
  });
  assert.deepEqual(groupHeader(groups, 'keyboard'), {
    groupId: 'input',
    title: 'Input',
    pages: ['keyboard', 'touchpad'],
    selected: 'keyboard',
    showSegments: true,
  });
  assert.equal(groupHeader(groups, 'nope'), null);
});

test('a two-page group keeps its title even when only one of its pages is enabled', () => {
  const groups = homeGroups(layout(['usage'], ['system', false], ['keyboard'], ['touchpad', false]));
  assert.equal(groupHeader(groups, 'usage').title, 'Monitor');
  assert.equal(groupHeader(groups, 'usage').showSegments, false);
  assert.equal(groupHeader(groups, 'keyboard').title, 'Input');
});

test('monitor card is dashes before the first snapshot', () => {
  assert.deepEqual(monitorCard(null), {
    cpu: { text: '--', fill: 0, level: 'normal' },
    gpu: { text: '--', fill: 0, level: 'normal' },
    fan: null,
  });
});

test('monitor card reads CPU load and the GPU temperature with a bar and fan', () => {
  const snapshot = sampleSystem(1000);
  const card = monitorCard(snapshot);
  assert.equal(card.cpu.text, '23%');
  assert.ok(Math.abs(card.cpu.fill - 0.234) < 1e-9);
  assert.equal(card.gpu.text, '54.0 °C');
  assert.ok(Math.abs(card.gpu.fill - 0.54) < 1e-9);
  assert.equal(card.gpu.level, 'normal');
  assert.deepEqual(card.fan, { text: '1180 RPM', valueRpm: 1180 });
});

test('monitor card uses the first finite fan sensor from any section', () => {
  const generic = sampleSystem(1000);
  generic.sensors = [
    { id: 'gpu-temp', label: 'GPU Core', group: 'GPU', kind: 'SENSOR_KIND_TEMPERATURE_C', value: 54 },
    { id: 'fan-1', label: 'Fan #1', group: 'Nuvoton', kind: 'SENSOR_KIND_FAN_RPM', value: 760 },
    { id: 'gpu-fan', label: 'GPU Fan', group: 'GPU', kind: 'SENSOR_KIND_FAN_RPM', value: 900 },
  ];
  assert.deepEqual(monitorCard(generic).fan, { text: '760 RPM', valueRpm: 760 });

  const skipped = sampleSystem(1000);
  skipped.sensors = [
    { id: 'fan-bad', label: 'Fan bad', group: 'Cooling', kind: 'SENSOR_KIND_FAN_RPM', value: null },
    { id: 'fan-ok', label: 'Fan ok', group: 'Cooling', kind: 'SENSOR_KIND_FAN_RPM', value: 500 },
  ];
  assert.deepEqual(monitorCard(skipped).fan, { text: '500 RPM', valueRpm: 500 });
});

test('monitor card marks hot GPU readings and shows dashes when the sensor is missing', () => {
  const hot = sampleSystem(1000);
  hot.sensors = [{ id: 'gpu-temp', label: 'GPU Core', group: 'GPU', kind: 'SENSOR_KIND_TEMPERATURE_C', value: 91 }];
  const card = monitorCard(hot);
  assert.equal(card.gpu.text, '91.0 °C');
  assert.equal(card.gpu.level, 'danger');
  assert.equal(card.fan, null);

  const missing = monitorCard({ ...sampleSystem(1000), sensors: [] });
  assert.equal(missing.gpu.text, '--');
  assert.equal(missing.gpu.fill, 0);
  assert.equal(missing.cpu.text, '23%');
});

test('buttons card shows the first four macros in section order with a count caption', () => {
  const catalog = {
    macros: [
      { id: 'g1', label: 'Group one', group: 'Work' },
      { id: 'u1', label: 'Ungrouped', group: '' },
      { id: 'g2', label: 'Group two', group: 'Work' },
      { id: 'u2', label: 'Second ungrouped', group: '  ' },
      { id: 'u3', label: 'Fifth overall', group: '' },
    ],
  };
  const card = buttonsCard(catalog);
  assert.equal(card.count, 5);
  assert.equal(card.caption, '5 macros');
  assert.deepEqual(card.keys.map((item) => item.id), ['u1', 'u2', 'u3', 'g1']);
});

test('buttons card hides the caption at zero and before the catalog arrives', () => {
  assert.deepEqual(buttonsCard(null), { count: 0, caption: '', keys: [] });
  assert.deepEqual(buttonsCard({ macros: [] }), { count: 0, caption: '', keys: [] });
  assert.equal(buttonsCard({ macros: [{ id: 'one', label: 'One' }] }).caption, '1 macro');
  assert.deepEqual(buttonsCard(sampleMacros(1000)).keys.map((item) => item.id), ['lock', 'restart', 'open-docs', 'standup']);
});

test('media card names the track and enables transport with the media page rules', () => {
  const playing = mediaCard(sampleMedia(1000), 'ready');
  assert.equal(playing.caption, 'Night Drive');
  assert.equal(playing.playing, true);
  assert.deepEqual(playing.controls, { previous: true, play: true, next: true });

  const offline = mediaCard(sampleMedia(1000), 'offline');
  assert.deepEqual(offline.controls, { previous: false, play: false, next: false });

  const limited = mediaCard({ ...sampleMedia(1000), canControl: false, canNext: false }, 'ready');
  assert.equal(limited.playing, true);
  assert.deepEqual(limited.controls, { previous: false, play: false, next: false });

  const paused = mediaCard({ ...sampleMedia(1000), state: 'PLAYBACK_STATE_PAUSED', canPrevious: false }, 'ready');
  assert.equal(paused.playing, false);
  assert.deepEqual(paused.controls, { previous: false, play: true, next: true });
});

test('media card shows Nothing playing without a track', () => {
  for (const media of [null, { available: false, unavailableReason: 'No player' }, { ...sampleMedia(1000), title: '', players: [] }]) {
    const card = mediaCard(media, 'ready');
    assert.equal(card.caption, 'Nothing playing');
    assert.equal(card.playing, false);
    assert.deepEqual(card.controls, { previous: false, play: false, next: false });
  }
});
