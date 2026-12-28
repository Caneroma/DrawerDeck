// The Voice tile: the Discord channel of the PC on the Deck (4 by 2 or 2 by 1) and in the tablet's side column (the same tile, in
// its section). The channel's name is a raised key: a tap opens the sheet of channels (deck/voice-sheet.js). Mute, Deafen and Leave
// are its own buttons and ask the PC (SetVoice); the two channel buttons ask it to join (JoinVoice). What it shows is decided by
// deck/voice-model.js. Its look is docs/mockups/step-31 (css/new-buttons.css, the voice block).
import { h, setText, button, press, drawIcon } from '../look/core.js';
import { voiceView } from './voice-model.js';
import { sheetWhoOf, faceLabelOf } from './voice-people-model.js';

// the object URL of each picture (by its wire id), kept while the page is open: a picture is asked once and shown on every tile.
// Most recently shown last; at most PICTURE_URLS_KEPT are kept, the oldest are revoked (a shown face's URL is touched at each paint).
const pictureUrls = new Map();
const PICTURE_URLS_KEPT = 100;
function keepUrl(picture, url) {
  pictureUrls.delete(picture);
  pictureUrls.set(picture, url);
  while (pictureUrls.size > PICTURE_URLS_KEPT) {
    const [old, oldUrl] = pictureUrls.entries().next().value;
    pictureUrls.delete(old);
    URL.revokeObjectURL?.(oldUrl);
  }
}

// the picture comes over the letter when it has come (at once when its URL is known); the letter stays when there is none.
// A question that failed is asked again by a later paint, 60 s on at the earliest (the store decides). Shared with the sheet of people.
export function showPictureOn(face, picture, onPicture = () => null) {
  if (pictureUrls.has(picture)) return placePicture(face, picture);
  if (face.querySelector('.vpic')) return;
  Promise.resolve(onPicture(picture)).then((value) => {
    if (!value || !URL.createObjectURL || pictureUrls.has(picture)) return placePicture(face, picture);
    keepUrl(picture, URL.createObjectURL(new Blob([value.data], { type: value.mime })));
    placePicture(face, picture);
  });
}
function placePicture(face, picture) {
  if (!pictureUrls.has(picture)) return;
  keepUrl(picture, pictureUrls.get(picture));   // a shown face's URL is used at each paint, so it is not revoked
  if (!face.querySelector('.vpic')) face.prepend(h('img', { class: 'vpic', alt: '', src: pictureUrls.get(picture) }));
}

/**
 * `onOpen()` runs on a tap on the channel's name; `onJoin(id)` and `onSet(change)` are the store's requests. `paint({ voice, pcNow,
 * online, note })` shows the tile; `voice` is the PC's Voice (null until it comes); `note` is the button's own words for a device that
 * gets no Voice. `onPicture(picture)` is the store's GetVoicePicture ({ mime, data } or null). Returns { el, paint(next), dispose() }.
 */
// Leave and Join stand in the same place: after the tile changes between "in a channel" and "in none", its keys take no tap for this long
const CALM_MS = 600;
// the faces of a tile by the screen: 52 on a phone, 64 on a tablet (layout A of docs/mockups/step-38)
const bigFace = () => (globalThis.matchMedia?.('(min-width: 900px) and (min-height: 481px)')?.matches ? 64 : 52);
/**
 * How a tile's faces fit its room: `width` and `height` of the faces' row in px (the height is what is left under the head), `count`
 * people, `big` the largest face. Returns the face's `size`, `names` (the names stand under the faces, several people), `solo` (one
 * person: the name stands beside the face), `shown` faces and `rest` more ("+N", which takes the last place). Without a width (not
 * in the page yet) every face shows.
 */
export const FACE_GAP = 12;
export function faceRoom({ width, height, count, big = 52 }) {
  const tier = big - 12;
  const size = height >= big + 20 ? big : height >= tier + 8 ? tier : Math.max(24, height - 9);
  const named = size === big;
  const names = named && count > 1, solo = named && count === 1;
  if (!(width > 0)) return { size, names, solo, shown: count, rest: 0 };
  const fits = Math.max(1, Math.floor((width + FACE_GAP) / (size + FACE_GAP)));
  const shown = count <= fits ? count : fits - 1;
  return { size, names, solo, shown, rest: count - shown };
}
export function createVoiceTile({ kind = 'tile', onOpen = () => {}, onJoin = () => {}, onSet = () => {}, onPicture = () => null, onFace = () => {} } = {}) {
  let inNow = null, calmUntil = 0, opens = true, shownCount = 0, faceWhos = [];
  const calm = () => performance.now() < calmUntil;
  const tileKind = kind === 'tile';
  const vn = h('b', { class: 'vn' }), vs = h('span', { class: 'vs' }), vtime = h('span', { class: 'vtime num' });
  const go = h('span', { class: 'go', icon: 'caret-down', 'aria-hidden': 'true' });
  const name = h('button', { type: 'button', class: 'vname' }, h('span', { class: 'vt' }, vn, vs), go);
  const faces = h('div', { class: 'vfaces' });
  const moreFace = h('span', { class: 'vface more' });
  let moreWrap = h('span', { class: 'fw' }, moreFace);
  const open = button({ label: 'Open Discord', color: 'blue', cls: 'vopen', tap: () => onSet({ show: true }) });
  // the 4 by 2 tile: three square keys with pictures only, in the head (their words are the labels)
  const mute = button({ label: 'Mute', icon: tileKind ? 'microphone' : undefined, color: 'green', cls: 'vb mute', tap: () => onSet({ muted: mute.dataset.on === 'true' }) });
  const deaf = button({ label: 'Deafen', icon: tileKind ? 'headphones' : undefined, color: 'green', cls: 'vb deaf', tap: () => onSet({ deafened: deaf.dataset.on === 'true' }) });
  const leave = button({ label: 'Leave', title: 'Leave', icon: tileKind ? 'phone-disconnect' : undefined, color: 'coral', cls: 'vb leave', tap: () => { if (!calm()) onSet({ leave: true }); } });
  const keys = h('div', { class: 'vbtns' }, mute, deaf, leave);
  const bw = (b) => { const word = h('span', { class: 'bw' }); b.querySelector('.cap').append(word); return word; };
  const muteWord = bw(mute), deafWord = bw(deaf);
  const joins = [0, 1].map((i) => button({ label: 'Join', color: 'blue', cls: 'vj', tap: () => { const id = joins[i].dataset.id; if (id && !calm()) onJoin(id); } }));
  // the 2 by 1 tile: the whole left column is the key of the channels, so the faces and the time stand in it
  const small = kind === 'small';
  if (small) name.replaceChildren(h('span', { class: 'vpill' }, ...name.children), h('span', { class: 'vrow' }, faces, vtime));
  const low = h('div', { class: 'vlow' }, small ? null : faces, tileKind ? null : keys);
  const el = h('div', { class: `vtile ${kind}` },
    h('div', { class: 'vhead' }, name, small || tileKind ? null : vtime, tileKind ? keys : null),
    open,
    low,
    h('div', { class: 'vout' }, ...joins));
  el.dataset.kind = kind;
  press(name, { tap: () => { if (opens) onOpen(); } });
  let sig = '';
  let faceEls = [];
  const ro = tileKind && globalThis.ResizeObserver ? new ResizeObserver(() => placeFaces()) : null;
  ro?.observe(low);

  const showPicture = (face, picture) => showPictureOn(face, picture, onPicture);

  // a face's element is built once; a change of talk or mute only changes its class, its mark and its words
  // (a face is a button while the sound is sent: its tap opens the person's sheet)
  function buildFace(f, editable) {
    const face = h('span', { class: 'vface', 'data-c': f.colour }, f.initial), fs = h('span', { class: 'fs' });
    const names = h('span', { class: 'fn' }, h('span', { class: 'fnm' }, f.name), fs);
    if (!editable) return { face, fs, wrap: h('span', { class: 'fw' }, face, names) };
    const wrap = h('button', { type: 'button', class: 'fw fbtn' }, face, names);
    press(wrap, { tap: () => onFace(sheetWhoOf(f)) });
    return { face, fs, wrap };
  }
  // the room of a tile: its faces, names and "+N" fit the row (and again after each resize); the other kinds show what the view says
  function placeFaces() {
    if (!tileKind) return;
    const room = faceRoom({ width: low.clientWidth, height: low.clientHeight, count: faceEls.length, big: bigFace() });
    shownCount = room.shown;
    faceEls.forEach((e, i) => { e.wrap.hidden = i >= room.shown; });
    setText(moreFace, `+${room.rest}`);
    moreWrap.hidden = room.rest === 0;
    el.style.setProperty('--fs', `${room.size}px`);
    faces.classList.toggle('names', room.names);
    faces.classList.toggle('solo', room.solo);
  }
  function paintFace({ face, fs, wrap }, f) {
    face.classList.toggle('talk', f.talks);
    setText(fs, f.talks ? 'Talking' : f.muted ? 'Muted' : '');
    if (wrap.tagName === 'BUTTON') wrap.setAttribute('aria-label', faceLabelOf(f));
    else face.setAttribute('aria-label', f.name + (f.muted ? ', muted' : ''));
    const mark = face.querySelector('.mb');
    if (f.muted && !mark) face.append(h('span', { class: 'mb', icon: 'microphone-slash', 'aria-hidden': 'true' }));
    else if (!f.muted && mark) mark.remove();
  }

  function paint({ voice = null, pcNow = 0, online = true, note = '' } = {}) {
    const view = voiceView({ voice, kind, pcNow, note });
    if (inNow !== null && (view.status === 'in') !== inNow) calmUntil = performance.now() + CALM_MS;
    inNow = view.status === 'in';
    el.classList.toggle('off', view.off || view.status === 'wait' || !online);
    el.classList.toggle('out', view.status === 'alone');
    el.classList.toggle('in', view.status === 'in');
    el.dataset.status = view.status;
    open.hidden = !view.open;
    open.setAttribute('aria-disabled', String(!online));
    setText(vn, view.title);
    setText(vs, tileKind ? [view.server, view.time].filter(Boolean).join(', ') : view.subline || view.server);
    setText(vtime, view.time);
    opens = view.opens;
    name.setAttribute('aria-disabled', String(view.off || !online || !view.opens));
    name.classList.toggle('plain', !view.opens);
    go.hidden = !view.opens;
    el.classList.toggle('no-mic', !view.mute.shown);
    el.classList.toggle('no-join', !view.opens);
    mute.hidden = !view.mute.shown;
    deaf.hidden = !view.mute.shown;
    leave.hidden = !view.leave.shown;
    el.classList.toggle('no-keys', !view.mute.shown && !view.leave.shown);
    // without "Join and leave channels" the name is plain text: no button for the finger or the screen reader
    if (view.opens) {
      name.removeAttribute('role'); name.tabIndex = 0;
      name.setAttribute('aria-label', [view.title, view.server].filter(Boolean).join(', ') + ', opens the list of channels');
    } else {
      name.setAttribute('role', 'none'); name.tabIndex = -1; name.removeAttribute('aria-label');
    }
    faceWhos = view.faces.map(sheetWhoOf);
    const key = view.faces.map((f) => `${f.id}|${f.name}|${f.colour}|${f.picture}`).join(',') + `|${view.rest}|${view.editable}`;
    if (key !== sig) {
      sig = key;
      faceEls = view.faces.map((f) => buildFace(f, view.editable));
      moreWrap = view.editable ? h('button', { type: 'button', class: 'fw fbtn more' }, moreFace) : h('span', { class: 'fw' }, moreFace);
      if (view.editable) press(moreWrap, { tap: () => { if (faceWhos[shownCount]) onFace(faceWhos[shownCount]); } });
      faces.replaceChildren(...faceEls.map((e) => e.wrap), moreWrap);
    }
    view.faces.forEach((f, i) => {
      paintFace(faceEls[i], f);
      if (f.picture) showPicture(faceEls[i].face, f.picture);
    });
    setText(moreFace, `+${view.rest}`);
    moreWrap.hidden = view.rest === 0;
    placeFaces();
    el.classList.toggle('nofaces', view.status === 'in' && view.faces.length === 0);
    // a muted key lies dark with a coral picture on the tile (never the look of Leave)
    const micOff = !view.mute.lit, deafOff = !view.deaf.lit;
    if (tileKind) {
      drawIcon(mute.querySelector('.ic'), micOff ? 'microphone-slash' : 'microphone');
      drawIcon(deaf.querySelector('.ic'), 'headphones');
    }
    mute.classList.toggle('mut', tileKind && micOff);
    deaf.classList.toggle('mut', tileKind && deafOff);
    mute.setAttribute('aria-label', `Mute, ${view.mute.word}`);
    deaf.setAttribute('aria-label', `Deafen, ${view.deaf.word}`);
    mute.dataset.on = String(view.mute.lit);
    mute.classList.toggle('lit', view.mute.lit);
    mute.dataset.c = tileKind && micOff ? 'slate' : view.mute.colour;
    setText(muteWord, view.mute.word);
    mute.setAttribute('aria-disabled', String(!view.mute.enabled || !online));
    deaf.dataset.on = String(view.deaf.lit);
    deaf.classList.toggle('lit', view.deaf.lit);
    deaf.dataset.c = tileKind && deafOff ? 'slate' : view.deaf.colour;
    setText(deafWord, view.deaf.word);
    deaf.setAttribute('aria-disabled', String(!view.mute.enabled || !online));
    leave.setAttribute('aria-disabled', String(!view.leave.enabled || !online));
    joins.forEach((b, i) => {
      const j = view.joins[i];
      b.dataset.id = j ? j.id : '';
      b.dataset.c = j ? j.colour : 'blue';
      b.hidden = !j;
      setText(b.querySelector('.lb'), j ? `Join ${j.name}` : '');
      b.setAttribute('aria-disabled', String(!online));
    });
    return view;
  }

  return { el, paint, dispose() { ro?.disconnect(); } };
}
