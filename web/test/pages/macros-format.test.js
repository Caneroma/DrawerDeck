import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatDuration, statusLabel, parseHexColor, isTerminal } from '../../public/js/pages/macros-format.js';

test('durations read as seconds under a minute and minutes after', () => {
  assert.equal(formatDuration(0), '0.0s');
  assert.equal(formatDuration(-5000), '0.0s');
  assert.equal(formatDuration(800), '0.8s');
  assert.equal(formatDuration(12_345), '12.3s');
  assert.equal(formatDuration(59_999), '60.0s');
  assert.equal(formatDuration(60_000), '1m 00s');
  assert.equal(formatDuration(65_000), '1m 05s');
  assert.equal(formatDuration(3_661_000), '61m 01s');
});

test('every run state has a plain word', () => {
  assert.equal(statusLabel('MACRO_RUN_STATE_RUNNING'), 'Running');
  assert.equal(statusLabel('MACRO_RUN_STATE_SUCCEEDED'), 'Succeeded');
  assert.equal(statusLabel('MACRO_RUN_STATE_FAILED'), 'Failed');
  assert.equal(statusLabel('MACRO_RUN_STATE_TIMED_OUT'), 'Timed out');
  assert.equal(statusLabel('MACRO_RUN_STATE_UNSPECIFIED'), 'Unknown');
});

test('only succeeded, failed and timed out runs are final', () => {
  assert.equal(isTerminal('MACRO_RUN_STATE_RUNNING'), false);
  assert.equal(isTerminal('MACRO_RUN_STATE_SUCCEEDED'), true);
  assert.equal(isTerminal('MACRO_RUN_STATE_FAILED'), true);
  assert.equal(isTerminal('MACRO_RUN_STATE_TIMED_OUT'), true);
  assert.equal(isTerminal('MACRO_RUN_STATE_UNSPECIFIED'), false);
});

test('only a strict #RRGGBB colour from the PC is used', () => {
  assert.equal(parseHexColor('#5EEAD4'), '#5EEAD4');
  assert.equal(parseHexColor(' #5eead4 '), '#5eead4');
  assert.equal(parseHexColor('red'), null);
  assert.equal(parseHexColor('#FFF'), null);
  assert.equal(parseHexColor('#GGGGGG'), null);
  assert.equal(parseHexColor(undefined), null);
});
