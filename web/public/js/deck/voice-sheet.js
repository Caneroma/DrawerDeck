// The sheet "Voice channels": the servers of the PC's Discord and their voice channels, with how many are inside and "Join" for
// each. The channel one is in is lit and says "Joined"; a tap on it does nothing. The sheet follows the store while it is open
// (deck/voice-model.js says the words). The store watches the voice stream while the sheet is open (see deck/deck.js).
import { h, button, sheet } from '../look/core.js';
import { serversOf } from './voice-model.js';

/** Opens the sheet over `root`. `store` gives the Voice (subscribe, getState) and joinVoice(id); `onClose()` runs when it shuts. Returns close(). */
export function openVoiceSheet({ root, store, onJoined = () => {}, onClose = () => {} }) {
  const list = h('div', { class: 'vclist' });
  const none = h('p', { class: 'soft vnone', hidden: true }, 'Discord has no voice channels to show');
  const body = h('div', { class: 'alsheet vsheet' }, h('h2', {}, 'Voice channels'), list, none);
  let unsubscribe = () => {};
  function paint() {
    const voice = store.getState().voice;
    const servers = serversOf(voice?.channels ?? [], voice?.peopleHidden === true);
    list.replaceChildren(...servers.flatMap(({ server, rows }) => [
      h('h3', { class: 'srv' }, server),
      ...rows.map((row) => {
        const join = row.here
          ? button({ label: 'Joined', color: 'cyan', lit: true, cls: 'vjoin', tap: () => {} })
          : button({ label: 'Join', color: 'blue', cls: 'vjoin', tap: async () => { const r = await store.joinVoice(row.id); if (r.ok) { close(); onJoined(row); } } });
        return h('div', { class: 'chrow' + (row.here ? ' here' : '') },
          h('div', { class: 'tx' }, h('b', {}, row.name), h('span', { class: 'inside soft', hidden: row.line === '' }, row.line)), join);
      }),
    ]));
    none.hidden = servers.length > 0;
  }
  const close = sheet(root, 'Voice channels', body, { onClose: () => { unsubscribe(); onClose(); } });
  unsubscribe = store.subscribe(paint);
  paint();
  return close;
}
