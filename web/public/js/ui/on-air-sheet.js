// The On air sheet: opened by a tap on the line under the PC's name while something is on air. Its rows say which program uses
// the mic and which uses a camera, and since when (ui/on-air-model.js); Mute my mic sends the mute to the PC (it needs the right
// to run, SCOPE_MACROS_RUN). It follows the store while it is open and closes when nothing is on air any more.
import { h, setText, sheet, press } from '../look/core.js';
import { onAirLine, onAirRows, muteWords, showsMute } from './on-air-model.js';

const RUN = 'SCOPE_MACROS_RUN';

/** Opens the sheet inside `root`. `onClosed()` runs however it closes. Returns the close() of the sheet. `sheetOf` is the page's
 *  sheet (a test puts its own in its place). */
export function openOnAirSheet({ root, store, onClosed = () => {}, sheetOf = sheet }) {
  const title = h('h2', {}, 'On air');
  const rows = h('div', { class: 'oa-rows' });
  const reason = h('p', { class: 'reason', role: 'alert', hidden: true });
  const muteLabel = h('span', { class: 'lb' }, muteWords(false));
  // Mute my mic is the dark red key; Unmute my mic the plain grey one
  const mute = h('button', { type: 'button', class: 'key btn oa-mute', 'data-c': 'coral' }, h('span', { class: 'cap' }, muteLabel));
  press(mute, {
    tap: async () => {
      const s = store.getState();
      reason.hidden = true;
      const r = await store.muteMic(!(s.onAir?.micMuted === true));
      if (!r.ok) { setText(reason, r.message || 'Could not change the mic.'); reason.hidden = false; }
    },
  });
  // what the PC cannot see, and nothing else is on air: the words say so instead of rows (the drawing's words)
  const unseen = h('div', { class: 't-sheet', hidden: true }, h('p', {}, 'Your PC does not tell DrawerDeck which programs use them right now. Somebody could be on air, and it would not show here.'),
    h('p', { class: 't-do' }, h('span', { icon: 'arrow-clockwise' }), h('span', {}, 'DrawerDeck asks again every few seconds.')));
  const body = h('div', { class: 'ssheet on-air-sheet' }, title, rows, unseen, mute, reason);
  let unsubscribe = null;
  let shut = null;
  const finish = () => {
    unsubscribe?.();
    unsubscribe = null;
    onClosed();
  };

  function paint() {
    const s = store.getState();
    const line = onAirLine(s.onAir, { online: s.connection === 'ready' });
    if (!line) {
      shut?.();   // nothing is on air any more: the sheet goes
      return;
    }
    const list = onAirRows(s.onAir, { offsetMs: s.pcClockOffsetMs ?? 0 });
    const only = line.kind === 'unknown';
    setText(title, only ? 'Mic and camera' : 'On air');
    rows.hidden = only;
    unseen.hidden = !only;
    rows.replaceChildren(...list.map((r) => h('div', { class: 'oa-row' }, h('span', { class: 'soft' }, r.label), h('b', {}, r.text))));
    const canMute = (s.scopes ?? []).includes(RUN) && showsMute(s.onAir);
    mute.hidden = only || !canMute;
    const muted = s.onAir?.micMuted === true;
    setText(muteLabel, muteWords(muted));
    mute.dataset.c = muted ? 'slate' : 'coral';
  }

  shut = sheetOf(root, 'On air', body, { onClose: finish });
  unsubscribe = store.subscribe(paint);
  paint();
  return shut;
}
