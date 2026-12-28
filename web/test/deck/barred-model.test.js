// What the Deck draws for a button that is not allowed yet: a plain key, whatever its kind.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isBarred, drawnAs } from '../../public/js/deck/barred-model.js';

const KINDS = {
  CONTROL_WHEEL: 'level', CONTROL_SLIDER: 'level', CONTROL_ONE_OF_A_FEW: 'level',
  CONTROL_MUSIC: 'tile', CONTROL_LIMITS: 'tile', CONTROL_TIMER: 'tile', CONTROL_TALK: 'tile', CONTROL_INFO: 'tile',
  CONTROL_BUTTON: 'key',
};

test('a button that is not allowed yet is drawn as a plain key, for every kind', () => {
  for (const control of Object.keys(KINDS)) {
    assert.equal(isBarred({ id: 'x', control, notAllowed: true }), true, control);
    assert.equal(drawnAs({ id: 'x', control, notAllowed: true }), 'key', control);
  }
});

test('an allowed button is drawn as its own kind', () => {
  for (const [control, kind] of Object.entries(KINDS)) {
    // An info tile without its info is a program button (app-model), so it needs one to be a tile.
    const info = control === 'CONTROL_INFO' ? { infoOf: 'release' } : {};
    assert.equal(drawnAs({ id: 'x', control, notAllowed: false, ...info }), kind, control);
    assert.equal(drawnAs({ id: 'x', control, ...info }), kind, control);
    assert.equal(isBarred({ id: 'x', control, ...info }), false, control);
  }
});

test('a switch that is not allowed is a plain key too', () => {
  assert.equal(drawnAs({ id: 'dnd', control: 'CONTROL_BUTTON', isSwitch: true, notAllowed: true }), 'key');
});
