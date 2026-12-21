// DOM for the Media track screen. The layout plan (media-layout.js) decides sizes and which rows
// exist; this file places the same nodes in one column (portrait) or two (landscape) and paints
// values. Handlers come from media.js, so this file never talks to the store.
import { el } from '../ui/dom.js';
import { press } from '../ui/press.js';
import { iconElement } from '../ui/icons-dom.js';
import { dropdown } from '../ui/dropdown.js';
import { formatVolumePercent } from './media-format.js';
import { MEDIA_COPY } from './media-copy.js';

export function buildTrackView({ handlers, wheelNode, doc = globalThis.document }) {
  const btn = (className, label, icon, onClick, extra = {}) => {
    const node = el('button', {
      className: `media-btn ${className}`,
      attrs: { type: 'button', 'aria-label': label, title: label },
      on: { click: onClick },
    }, iconElement(icon, { className: 'icon' }));
    if (extra.pressed !== undefined) node.setAttribute('aria-pressed', String(extra.pressed));
    return press(node);
  };
  const playerRow = el('div', { className: 'media-player' });
  const artImg = el('img', { className: 'media-art-img', attrs: { alt: '', hidden: true } });
  const artPlaceholder = el('span', { className: 'media-art-placeholder', attrs: { 'aria-hidden': 'true' } }, iconElement('music', { className: 'icon' }));
  const art = el('div', { className: 'media-art' }, artImg, artPlaceholder);
  const title = el('p', { className: 'media-title' });
  const artist = el('p', { className: 'media-artist' });
  const album = el('p', { className: 'media-album' });
  const info = el('div', { className: 'media-info' }, title, artist, album);

  const seek = el('input', {
    className: 'media-seek',
    attrs: { type: 'range', min: '0', max: '1000', step: '1', 'aria-label': MEDIA_COPY.seek, 'aria-valuetext': '' },
  });
  const elapsed = el('span', { className: 'media-time', attrs: { 'aria-label': MEDIA_COPY.elapsed } });
  const remaining = el('span', { className: 'media-time media-time--end', attrs: { 'aria-label': MEDIA_COPY.remaining } });
  seek.addEventListener('input', () => handlers.onSeekInput(Number(seek.value) / 1000));
  seek.addEventListener('change', () => handlers.onSeekCommit(Number(seek.value) / 1000));
  const scrub = el('div', { className: 'media-scrub' }, seek, el('div', { className: 'media-times' }, elapsed, remaining));

  const shuffle = btn('media-side', MEDIA_COPY.shuffle, 'shuffle', handlers.onShuffle, { pressed: false });
  const previous = btn('media-side', MEDIA_COPY.previous, 'previous', handlers.onPrevious);
  const next = btn('media-side', MEDIA_COPY.next, 'next', handlers.onNext);
  const repeat = btn('media-side', MEDIA_COPY.repeat, 'repeat', handlers.onRepeat, { pressed: false });
  const playIcon = el('span', { className: 'media-play-icon' }, iconElement('play', { className: 'icon' }));
  const pauseIcon = el('span', { className: 'media-pause-icon' }, iconElement('pause', { className: 'icon' }));
  const playButton = press(el('button', {
    className: 'media-play',
    attrs: { type: 'button', 'aria-label': MEDIA_COPY.play },
    on: { click: handlers.onPlayPause },
  }, playIcon, pauseIcon));
  const transport = el('div', { className: 'media-transport' }, shuffle, previous, playButton, next, repeat);

  const back = el('button', { className: 'media-btn media-skip', attrs: { type: 'button' }, text: '-10 s', on: { click: handlers.onBack } });
  const forward = el('button', { className: 'media-btn media-skip', attrs: { type: 'button' }, text: '+10 s', on: { click: handlers.onForward } });
  press(back);
  press(forward);
  back.setAttribute('aria-label', MEDIA_COPY.back);
  forward.setAttribute('aria-label', MEDIA_COPY.forward);
  const skips = el('div', { className: 'media-skips' }, back, forward);

  const mute = btn('media-mute', MEDIA_COPY.mute, 'volume', handlers.onMute);
  const percent = el('span', { className: 'media-volume-value' });
  const wheelSlot = el('div', { className: 'media-wheel-slot' }, wheelNode);
  const volume = el('div', { className: 'media-volume' }, mute, wheelSlot, percent);
  const inline = el('div', { className: 'media-inline' }, skips, volume);

  const col1 = el('div', { className: 'media-col media-col-1' });
  const col2 = el('div', { className: 'media-col media-col-2' });
  const root = el('section', { className: 'media-track', attrs: { 'data-layout': 'portrait' } }, col1, col2);

  const refs = {
    root, col1, col2, playerRow, art, artImg, artPlaceholder, title, artist, album, info, seek, elapsed, remaining,
    scrub, shuffle, previous, next, repeat, playButton, transport, back, forward, skips, mute, percent, volume, inline,
    wheelSlot, dropdownKey: '',
  };
  return refs;
}

/** Puts the nodes in the layout the plan asks for, and sets the sizes from the plan as CSS variables. */
export function arrangeTrack(refs, plan) {
  const { root, col1, col2 } = refs;
  root.dataset.layout = plan.isLandscape ? 'landscape' : 'portrait';
  root.style.setProperty('--art', `${plan.artworkPx}px`);
  root.style.setProperty('--gap', `${plan.gapPx}px`);
  root.style.setProperty('--col-gap', `${plan.columnGapPx}px`);
  root.style.setProperty('--player-h', `${plan.playerRowPx}px`);
  root.style.setProperty('--info-h', `${plan.infoPx}px`);
  root.style.setProperty('--scrub-h', `${plan.scrubberPx}px`);
  root.style.setProperty('--play-h', `${plan.playButtonPx}px`);
  root.style.setProperty('--side-h', `${plan.sideButtonPx}px`);
  root.style.setProperty('--volume-h', `${plan.volumeRowPx}px`);
  root.style.setProperty('--pad-bottom', `${plan.bottomPadPx}px`);
  root.style.setProperty('--transport-gap', `${plan.transportGapPx}px`);
  root.style.setProperty('--play', `${plan.playButtonPx}px`);
  refs.inline.classList.toggle('is-inline', plan.volumeInline);
  refs.album.hidden = !plan.showAlbum;
  col1.replaceChildren();
  col2.replaceChildren();
  // The player row lives in the group header (see media.js), so the columns start at the artwork.
  if (plan.isLandscape) {
    col1.append(refs.art);
    col2.append(refs.info, refs.scrub, refs.transport);
    if (plan.volumeInline) col2.append(refs.inline);
    else col2.append(refs.skips, refs.volume);
  } else {
    col1.append(refs.art, refs.info, refs.scrub, refs.transport, refs.skips, refs.volume);
  }
  // Skips and volume are always shown when the plan has them; inline only places them in one row.
  refs.inline.hidden = !plan.volumeInline;
  refs.skips.hidden = !plan.showSkipButtons;
  refs.volume.hidden = false;
}

/** Paints the values for the current snapshot. `model` is built by media.js. */
export function paintTrack(refs, model) {
  refs.title.textContent = model.title;
  refs.artist.textContent = model.artist;
  refs.artist.hidden = !model.artist;
  refs.album.textContent = model.album;
  refs.album.hidden = !model.album || !model.showAlbum;
  paintArt(refs, model.artworkUrl, model.artworkAlt);
  paintPlayer(refs, model.player, model.ready, model.onSelectPlayer);
  refs.info.classList.toggle('is-dimmed', model.dimmed);
  refs.art.classList.toggle('is-dimmed', model.dimmed);
  refs.playButton.classList.toggle('is-playing', model.playing);
  refs.playButton.setAttribute('aria-label', model.playing ? MEDIA_COPY.pause : MEDIA_COPY.play);
  refs.playButton.disabled = !model.controls.play;
  refs.previous.disabled = !model.controls.previous;
  refs.next.disabled = !model.controls.next;
  refs.shuffle.disabled = !model.controls.shuffle;
  refs.shuffle.setAttribute('aria-pressed', String(model.shuffle));
  refs.shuffle.classList.toggle('is-on', model.shuffle);
  refs.repeat.disabled = !model.controls.repeat;
  refs.repeat.setAttribute('aria-pressed', String(model.repeat !== 'REPEAT_MODE_OFF'));
  refs.repeat.classList.toggle('is-on', model.repeat !== 'REPEAT_MODE_OFF');
  refs.repeat.dataset.mode = model.repeat === 'REPEAT_MODE_TRACK' ? 'track' : 'all';
  refs.back.disabled = !model.controls.skip;
  refs.forward.disabled = !model.controls.skip;
  paintSeek(refs, model);
  refs.mute.disabled = !model.volume.enabled;
  refs.mute.setAttribute('aria-label', model.volume.muted ? MEDIA_COPY.unmute : MEDIA_COPY.mute);
  refs.mute.classList.toggle('is-on', model.volume.muted);
  refs.mute.firstChild?.replaceWith(iconElement(model.volume.muted ? 'volume_off' : 'volume', { className: 'icon' }));
  refs.percent.textContent = model.volume.percent === null ? '' : formatVolumePercent(model.volume.percent / 100);
  refs.root.classList.toggle('is-muted', model.volume.muted);
}

export function paintSeek(refs, model) {
  refs.seek.disabled = !model.seek.enabled;
  refs.seek.value = String(Math.round(model.seek.fraction * 1000));
  refs.seek.setAttribute('aria-valuetext', model.seek.elapsedText);
  refs.elapsed.textContent = model.seek.elapsedText;
  refs.remaining.textContent = model.seek.remainingText;
}

function paintArt(refs, url, alt) {
  if (url) {
    if (refs.artImg.getAttribute('src') !== url) refs.artImg.setAttribute('src', url);
    refs.artImg.alt = alt;
    refs.artImg.hidden = false;
    refs.artPlaceholder.hidden = true;
  } else {
    refs.artImg.removeAttribute('src');
    refs.artImg.hidden = true;
    refs.artPlaceholder.hidden = false;
  }
}

function paintPlayer(refs, row, ready, onSelect) {
  refs.playerRow.hidden = row.kind === 'none';
  if (row.kind === 'text') {
    refs.dropdownKey = '';
    refs.playerRow.replaceChildren(el('span', { className: 'media-player-name', text: row.label }));
    return;
  }
  if (row.kind !== 'dropdown') {
    refs.dropdownKey = '';
    refs.playerRow.replaceChildren();
    return;
  }
  const key = row.entries.map((entry) => `${entry.id}:${entry.label}:${entry.selected}`).join('|');
  if (key === refs.dropdownKey) {
    refs.playerRow.querySelectorAll('.dropdown-trigger').forEach((trigger) => { trigger.disabled = !ready; });
    return;
  }
  refs.dropdownKey = key;
  const selected = row.entries.find((entry) => entry.selected) ?? row.entries[0];
  const menu = dropdown({
    label: MEDIA_COPY.player,
    options: row.entries.map((entry) => ({ id: entry.id, label: entry.label })),
    selectedId: selected.id,
    id: 'media-player',
    onSelect,
  });
  menu.node.querySelector('.dropdown-trigger').disabled = !ready;
  refs.playerRow.replaceChildren(menu.node);
}

/** The ids of the sources the dropdown lists, for tests of the paint key. */
export function playerKeyOf(row) {
  return row.kind === 'dropdown' ? row.entries.map((entry) => entry.id).join(',') : row.kind;
}
