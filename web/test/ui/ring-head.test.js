// The ringing timer's key in the header of the Music, Touchpad and PC pages (ui/ring-head.js): when it shows and when not
// (each page, the connection, the right to run buttons, several timers, a time over), the page's watch on the timers (counted),
// the 400 ms before a press takes, one stop for each ringing timer, the words once for the screen reader. A fake registry
// and a fake store stand in for the page; the model is pure (ui/ring-head-model.js).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRinging, RING_MS } from '../../public/js/deck/timer-model.js';
import { ringHeadOnPage, ringHeadList, ringHeadView, ringHeadStep, tapAllowed, stopRinging, createTimerWatch, settingsFocusTarget, headKeyMode, nameKeyWidth, headFits, TOUCH_WAIT_MS } from '../../public/js/ui/ring-head-model.js';

const UP = 'TIMER_STATE_UP', RUN = 'TIMER_STATE_RUNNING';
const up = (macroId, name = 'Tea') => ({ macroId, name, state: UP, lengthMs: 300_000, leftMs: 0 });
const running = (macroId, name = 'Eggs') => ({ macroId, name, state: RUN, lengthMs: 60_000, leftMs: 45_000 });
const PAGE = { tab: 'music', covered: false, joining: false, online: true, paired: true };

test('the key is on the Music, Touchpad and PC pages only: not the Deck, not under the calm clock, not on the join page', () => {
  for (const tab of ['music', 'touch', 'pc']) assert.equal(ringHeadOnPage({ ...PAGE, tab }), true, tab);
  assert.equal(ringHeadOnPage({ ...PAGE, tab: 'deck' }), false, 'the Deck has its own row');
  assert.equal(ringHeadOnPage({ ...PAGE, covered: true }), false, 'under the calm clock nothing changes');
  assert.equal(ringHeadOnPage({ ...PAGE, joining: true }), false);
});

test('the key is not on the page without a connection or a paired PC', () => {
  assert.equal(ringHeadOnPage({ ...PAGE, online: false }), false, 'the PC is not connected');
  assert.equal(ringHeadOnPage({ ...PAGE, paired: false }), false);
});

test('the list is the up timers the registry still rings: a running one is not in it, and a ringing that is over is not', () => {
  let t = 0;
  const ringing = createRinging({ now: () => t, later: () => 1, cancel: () => {} });
  const timers = [up('t2', 'Tea'), running('t6'), up('t3', 'Pizza')];
  ringing.seen('t2', true); ringing.seen('t3', true);
  const list = ringHeadList(timers, ringing, { receivedAt: 0, nowAt: 0 });
  assert.deepEqual(list.map((x) => x.macroId), ['t2', 't3']);
  const later = ringHeadList(timers, ringing, { receivedAt: 0, nowAt: RING_MS + 1 });
  assert.deepEqual(later, [], 'after the ringing time the key goes away');
});

test('the words: the name of one timer, "Timer" without a name, "2 timers" for two, and "Time up" for a device with no right', () => {
  const one = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: true, onPage: true });
  assert.equal(one.who, 'Tea'); assert.equal(one.sub, 'Tap to stop'); assert.equal(one.label, 'Tea, tap to stop'); assert.equal(one.canRun, true);
  assert.equal(ringHeadView({ list: [{ macroId: 't5', name: '' }], online: true, canRun: true, onPage: true }).who, 'Timer');
  const two = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }, { macroId: 't3', name: 'Pizza' }], online: true, canRun: true, onPage: true });
  assert.equal(two.who, '2 timers'); assert.deepEqual(two.ids, ['t2', 't3']); assert.equal(two.count, 2);
  const noRight = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: false, onPage: true });
  assert.equal(noRight.canRun, false); assert.equal(noRight.sub, 'Time up', 'it shows, says Time up, and is not pressed');
});

test('the key is not shown with no list, off the page, or with the PC away', () => {
  assert.equal(ringHeadView({ list: [], online: true, canRun: true, onPage: true }), null);
  assert.equal(ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: true, onPage: false }), null);
  assert.equal(ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: false, canRun: true, onPage: true }), null);
});

test('the key appears once, the words for the screen reader are said once, and a repaint says nothing again', () => {
  const view = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: true, onPage: true });
  const first = ringHeadStep(undefined, view, { nowAt: 1000 });
  assert.equal(first.show, true);
  assert.equal(first.announce, 'Tea: time is up');
  assert.equal(first.state.appearedAt, 1000);
  const again = ringHeadStep(first.state, view, { nowAt: 1500 });
  assert.equal(again.show, false, 'a repaint does not show it anew');
  assert.equal(again.announce, null, 'and says nothing again');
  assert.equal(again.state.appearedAt, 1000, 'the moment it appeared stays');
});

test('a second timer that rings is said once more; a key that goes away asks for the Settings button when it had the focus', () => {
  const one = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: true, onPage: true });
  const two = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }, { macroId: 't3', name: 'Pizza' }], online: true, canRun: true, onPage: true });
  const a = ringHeadStep(undefined, one, { nowAt: 0 });
  const b = ringHeadStep(a.state, two, { nowAt: 10 });
  assert.equal(b.announce, '2 timers: time is up');
  const gone = ringHeadStep(b.state, null, { nowAt: 20, focused: true });
  assert.equal(gone.hide, true);
  assert.equal(gone.focusGear, true, 'the focus is not lost to nowhere');
  assert.equal(ringHeadStep(b.state, null, { nowAt: 20, focused: false }).focusGear, false);
  assert.deepEqual(gone.state, { shown: false, appearedAt: 0, announced: [] });
});

test('a press takes only 400 ms after the key appeared, and never for a device with no right', () => {
  assert.equal(TOUCH_WAIT_MS, 400);
  const view = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: true, onPage: true });
  const state = ringHeadStep(undefined, view, { nowAt: 1000 }).state;
  assert.equal(tapAllowed(state, view, 1399), false, 'a finger that is already on its way does nothing');
  assert.equal(tapAllowed(state, view, 1400), true);
  const noRight = ringHeadView({ list: [{ macroId: 't2', name: 'Tea' }], online: true, canRun: false, onPage: true });
  assert.equal(tapAllowed(ringHeadStep(undefined, noRight, { nowAt: 0 }).state, noRight, 9999), false);
});

test('one stop for each ringing timer, and no stop for a key that is not shown', () => {
  const calls = [];
  const ringing = { stop: (id) => calls.push(['ring', id]) };
  const store = { stopTimer: (id) => calls.push(['store', id]) };
  stopRinging(['t2', 't3'], { ringing, store });
  assert.deepEqual(calls, [['ring', 't2'], ['store', 't2'], ['ring', 't3'], ['store', 't3']]);
  const none = [];
  stopRinging([], { ringing: { stop: () => none.push(1) }, store: { stopTimer: () => none.push(1) } });
  assert.equal(none.length, 0);
});

test('the page watches the timers while it is seen, connected and not under the calm clock: each watch counted once', () => {
  const watched = [];
  const store = { watch: (s) => watched.push(['watch', s]), unwatch: (s) => watched.push(['unwatch', s]) };
  const watch = createTimerWatch(store);
  // Deck, Music, Music again, Touchpad, calm clock covers, wake, PC page, Deck again
  const path = [
    ['deck', PAGE], ['music', PAGE], ['music', PAGE], ['touch', PAGE], ['touch', { ...PAGE, covered: true }],
    ['touch', PAGE], ['pc', PAGE], ['deck', PAGE],
  ];
  for (const [tab, p] of path) watch.sync(ringHeadOnPage({ ...p, tab }));
  assert.deepEqual(watched, [['watch', 'timers'], ['unwatch', 'timers'], ['watch', 'timers'], ['unwatch', 'timers']],
    'one watch when the page comes, one unwatch when it goes; none on the Deck, none left behind');
  assert.equal(watch.watching(), false);
});

test('the connection going away ends the watch, and the watch comes back with it', () => {
  const watched = [];
  const watch = createTimerWatch({ watch: () => watched.push('+'), unwatch: () => watched.push('-') });
  watch.sync(ringHeadOnPage({ ...PAGE }));
  watch.sync(ringHeadOnPage({ ...PAGE, online: false }));
  watch.sync(ringHeadOnPage({ ...PAGE, online: false }));
  watch.sync(ringHeadOnPage({ ...PAGE }));
  assert.deepEqual(watched, ['+', '-', '+']);
});

test('a key that goes away while it had the focus gives the focus to the Settings button that is on the screen', () => {
  const gear = { name: 'gear' }, rail = { name: 'rail' };
  assert.equal(settingsFocusTarget({ gearShown: true, gear, rail }), gear, 'a phone and a narrow tablet: the header\'s Settings');
  assert.equal(settingsFocusTarget({ gearShown: false, gear, rail }), rail, 'a wide tablet: the rail\'s Settings, the header\'s is not shown');
});

test('where the key stands: in the place of the PC\'s name when the name, the key and the rest do not fit (under 380 px), and always on the Touchpad on a phone on its side', () => {
  assert.equal(headKeyMode({ narrow: true, fits: false }), 'name', '320 and 360 wide: the key takes the name\'s place');
  assert.equal(headKeyMode({ narrow: true, fits: true }), 'flow', '375 wide, when it all fits: beside the name');
  assert.equal(headKeyMode({ narrow: false, fits: false }), 'flow', 'from 380 px, as now');
  assert.equal(headKeyMode({ touchSide: true, fits: true }), 'name', 'the Touchpad on its side: the switch and full screen do not move');
});

test('the room the key takes in the place of the name: as wide as the room, at most 170 px, never negative', () => {
  assert.equal(nameKeyWidth(200), 170);
  assert.equal(nameKeyWidth(100), 100);
  assert.equal(nameKeyWidth(-5), 0);
});

test('the name, the key (at least 120 px) and the rest fit with 8 px between them', () => {
  // a phone of 320 wide: 288 px inside the padding; the name 86, the clock 62 and Settings 46
  assert.equal(headFits({ available: 288, nameW: 86, othersW: 108, gaps: 3 }), false);
  // a phone of 375 wide: 343 px
  assert.equal(headFits({ available: 343, nameW: 86, othersW: 108, gaps: 3 }), true);
});
