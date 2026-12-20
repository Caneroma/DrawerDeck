import { test } from 'node:test';
import assert from 'node:assert/strict';
import { macroSections, macrosPageState, planKeyChanges } from '../../public/js/pages/macros-sections.js';

const macro = (id, group = '') => ({ id, label: id, group });

test('ungrouped macros come first with no heading, then named groups in first-seen order', () => {
  const sections = macroSections([macro('a', 'Dev'), macro('b'), macro('c', 'Dev'), macro('d')]);
  assert.deepEqual(sections.map((s) => s.group), ['', 'Dev']);
  assert.deepEqual(sections[0].macros.map((m) => m.id), ['b', 'd']);
  assert.deepEqual(sections[1].macros.map((m) => m.id), ['a', 'c']);
});

test('groups follow first appearance and keep the host order inside', () => {
  const sections = macroSections([macro('z1', 'Work'), macro('a1', 'Media'), macro('z2', 'Work'), macro('m1', 'Chat')]);
  assert.deepEqual(sections.map((s) => s.group), ['Work', 'Media', 'Chat']);
  assert.deepEqual(sections[0].macros.map((m) => m.id), ['z1', 'z2']);
});

test('a blank group counts as ungrouped, and group names are trimmed', () => {
  assert.deepEqual(macroSections([macro('a', '   '), macro('b', 'Dev')]).map((s) => s.group), ['', 'Dev']);
  const trimmed = macroSections([macro('a', ' Dev'), macro('b', 'Dev ')]);
  assert.equal(trimmed.length, 1);
  assert.deepEqual(trimmed[0].macros.map((m) => m.id), ['a', 'b']);
});

test('an empty catalog has no sections', () => {
  assert.deepEqual(macroSections([]), []);
});

test('the page is loading until a catalog arrives, empty with none, and a grid otherwise', () => {
  assert.equal(macrosPageState(null), 'loading');
  assert.equal(macrosPageState({ macros: [] }), 'empty');
  assert.equal(macrosPageState({ macros: [macro('a')] }), 'grid');
});

test('planKeyChanges says which keys enter, leave and stay when the catalog changes', () => {
  assert.deepEqual(planKeyChanges(['a', 'b'], ['b', 'c']), { entering: ['c'], leaving: ['a'], staying: ['b'] });
  assert.deepEqual(planKeyChanges([], ['a']), { entering: ['a'], leaving: [], staying: [] });
  assert.deepEqual(planKeyChanges(['a'], ['a']), { entering: [], leaving: [], staying: ['a'] });
});
