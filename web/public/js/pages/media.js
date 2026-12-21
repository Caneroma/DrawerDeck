// The Media page controller. It watches the media stream while the page is open, routes between the
// loading, unavailable, nothing-playing and track screens, and sends controls through the store.
// Pure rules live in media-layout.js, media-format.js and media-state.js; the DOM in media-view.js and
// wheel-view.js. Mount contract: see pages/index.js.
import { mediaLayoutPlan } from './media-layout.js';
import {
  formatMediaTime, remainingLabel, mediaPositionMs, seekFraction, seekPositionFor, nextRepeatMode,
  MEDIA_SKIP_MS, DragThrottle,
} from './media-format.js';
import { mediaScreenFor, playerRowFor, listedPlayers, titleText, isPlaying, isNewMediaSnapshot } from './media-state.js';
import { buildTrackView, arrangeTrack, paintTrack } from './media-view.js';
import { createVolumeWheel } from './wheel-view.js';
import { MEDIA_COPY } from './media-copy.js';

const CLOCK_TICK_MS = 250;

export function mount(container, ctx) {
  const { store, ui } = ctx;
  ensureStylesheet(container.ownerDocument ?? document);
  store.watch('media');

  const handlers = {
    onPrevious: () => send({ action: 'MEDIA_ACTION_PREVIOUS' }),
    onNext: () => send({ action: 'MEDIA_ACTION_NEXT' }),
    onPlayPause: () => {
      const target = !shownPlaying();
      pendingPlaying = target;
      send({ action: target ? 'MEDIA_ACTION_PLAY' : 'MEDIA_ACTION_PAUSE' });
      render(true);
    },
    onShuffle: () => send({ action: 'MEDIA_ACTION_SET_SHUFFLE', flag: !(media?.shuffle === true) }),
    onRepeat: () => send({ action: 'MEDIA_ACTION_SET_REPEAT', repeat: nextRepeatMode(media?.repeat) }),
    onBack: () => send({ action: 'MEDIA_ACTION_SEEK_BY', seekOffsetMs: -MEDIA_SKIP_MS }),
    onForward: () => send({ action: 'MEDIA_ACTION_SEEK_BY', seekOffsetMs: MEDIA_SKIP_MS }),
    onSeekInput: (fraction) => {
      seekDrag = fraction;
      render(true);
    },
    onSeekCommit: (fraction) => {
      const target = seekPositionFor(fraction, durationMs());
      seekDrag = null;
      seekHeld = target;
      send({ action: 'MEDIA_ACTION_SEEK_TO', positionMs: target });
      render(true);
    },
    onMute: () => {
      const target = !shownMuted();
      mutedOverride = target;
      store.setMute(target);
      render(true);
    },
    onSelectPlayer: (id) => send({ action: 'MEDIA_ACTION_SELECT_PLAYER', playerId: id }),
  };

  const wheel = createVolumeWheel({
    haptic: vibrate,
    reduceMotion: () => reduceMotion(),
    onChange: (fraction) => {
      volumeDrag = fraction;
      store.setVolume(fraction * 100);
    },
    onFinished: () => {
      volumeHeld = volumeDrag ?? volumeHeld;
      volumeDrag = null;
      render(true);
    },
    onUnmute: () => {
      mutedOverride = false;
      store.setMute(false);
    },
  });
  const refs = buildTrackView({ handlers, wheelNode: wheel.node });
  const stateSlot = el('div', 'media-state-slot', []);
  const root = el('div', 'media-page', [stateSlot, refs.root]);
  container.replaceChildren(root);
  // The player selector goes in the group header's actions slot, right aligned beside the title.
  const headerActions = ctx.headerActions ?? null;
  headerActions?.append(refs.playerRow);

  let media = null;
  let receivedAt = 0;
  let arrivedAt = null;
  let connection = null;
  let pendingPlaying = null;
  let mutedOverride = null;
  let volumeDrag = null;
  let volumeHeld = null;
  let seekDrag = null;
  let seekHeld = null;
  let artworkId = null;
  let artworkUrl = null;
  let artworkToken = 0;
  let clock = null;
  let lastPlan = null;

  function send(request) {
    store.mediaControl(request);
  }

  function shownPlaying() {
    return pendingPlaying ?? isPlaying(media);
  }

  function shownMuted() {
    return mutedOverride ?? media?.muted === true;
  }

  function durationMs() {
    return Number(media?.durationMs ?? 0);
  }

  function snapshotVolume() {
    return typeof media?.volume === 'number' && !Number.isNaN(media.volume) ? media.volume : null;
  }

  function shownVolumeFraction() {
    return volumeDrag ?? volumeHeld ?? snapshotVolume();
  }

  function render(force = false) {
    const state = store.getState();
    const mediaChanged = isNewMediaSnapshot(state.media, state.mediaReceivedAtMs, media, arrivedAt);
    const connectionChanged = state.connection !== connection;
    connection = state.connection;
    if (mediaChanged) {
      media = state.media;
      arrivedAt = state.mediaReceivedAtMs ?? null;
      receivedAt = arrivedAt ?? 0;
      pendingPlaying = null;
      mutedOverride = null;
      volumeHeld = null;
      seekHeld = null;
      if (media?.artworkId !== artworkId) loadArtwork(media?.artworkId ?? '');
    }
    if (!force && !mediaChanged && !connectionChanged) return;
    paint();
  }

  function paint() {
    const screen = mediaScreenFor(media);
    const ready = connection === 'ready';
    if (screen.kind !== 'track') {
      showState(screen);
      stopClock();
      return;
    }
    stateSlot.replaceChildren();
    refs.root.hidden = false;
    const rows = playerRowFor(media);
    const listed = listedPlayers(media);
    const plan = mediaLayoutPlan({
      width: container.clientWidth,
      height: container.clientHeight,
      landscape: container.clientWidth > container.clientHeight,
      hasSecondaryControls: media.canSeek === true,
      hasMultiplePlayers: listed.length > 1,
      playerRowInBody: false,
    });
    if (!samePlan(plan, lastPlan)) {
      arrangeTrack(refs, plan);
      lastPlan = plan;
    }
    const duration = durationMs();
    const playing = shownPlaying();
    const position = positionNow(playing);
    const fraction = seekDrag ?? seekFraction(position, duration);
    const volume = shownVolumeFraction();
    const muted = shownMuted();
    const seekEnabled = ready && media.canSeek === true && duration > 0;
    const model = {
      title: titleText(media.title),
      artist: media.artist ?? '',
      album: media.album ?? '',
      showAlbum: lastPlan.showAlbum,
      artworkUrl,
      artworkAlt: MEDIA_COPY.artwork.replace('{title}', titleText(media.title)),
      player: rows,
      onSelectPlayer: handlers.onSelectPlayer,
      ready,
      dimmed: media.state === 'PLAYBACK_STATE_STOPPED',
      playing,
      shuffle: media.shuffle === true,
      repeat: media.repeat,
      controls: {
        play: ready && media.canControl === true,
        previous: ready && media.canControl === true && media.canPrevious === true,
        next: ready && media.canControl === true && media.canNext === true,
        shuffle: ready && media.canShuffle === true,
        repeat: ready && media.canRepeat === true,
        skip: ready && media.canSeek === true,
        seek: seekEnabled,
      },
      seek: {
        enabled: seekEnabled,
        fraction,
        elapsedText: formatMediaTime(seekPositionFor(fraction, duration) || position),
        remainingText: remainingLabel(seekPositionFor(fraction, duration) || position, duration),
      },
      volume: {
        enabled: ready && snapshotVolume() !== null,
        muted,
        percent: volume === null ? null : Math.round(volume * 100),
      },
    };
    paintTrack(refs, model);
    if (headerActions) headerActions.hidden = refs.playerRow.hidden;
    wheel.setState({ percent: volume === null ? 0 : volume * 100, muted, enabled: model.volume.enabled });
    startClock();
  }

  function positionNow(playing) {
    if (seekDrag !== null) return seekPositionFor(seekDrag, durationMs());
    if (seekHeld !== null) return seekHeld;
    return mediaPositionMs({
      positionMs: media?.positionMs ?? 0,
      playing,
      durationMs: durationMs(),
      receivedAtMs: receivedAt,
      nowMs: Date.now(),
    });
  }

  function showState(screen) {
    refs.root.hidden = true;
    if (headerActions) headerActions.hidden = true;
    let node;
    if (screen.kind === 'loading') node = ui.stateView({ title: MEDIA_COPY.loading.title, body: MEDIA_COPY.loading.body });
    else if (screen.kind === 'unavailable') node = ui.stateView({ title: MEDIA_COPY.unavailable, body: screen.reason });
    else node = ui.stateView({ title: MEDIA_COPY.nothing.title, body: MEDIA_COPY.nothing.body });
    node.classList.add('media-state');
    stateSlot.replaceChildren(node);
    lastPlan = null;
  }

  function startClock() {
    if (clock !== null) return;
    clock = setInterval(() => {
      if (!shownPlaying() && seekDrag === null) return;
      const duration = durationMs();
      const position = positionNow(shownPlaying());
      const fraction = seekDrag ?? seekFraction(position, duration);
      refs.seek.value = String(Math.round(fraction * 1000));
      refs.elapsed.textContent = formatMediaTime(position);
      refs.remaining.textContent = remainingLabel(position, duration);
    }, CLOCK_TICK_MS);
  }

  function stopClock() {
    if (clock !== null) clearInterval(clock);
    clock = null;
  }

  function samePlan(a, b) {
    return b !== null && JSON.stringify(a) === JSON.stringify(b);
  }

  async function loadArtwork(id) {
    artworkId = id;
    const token = ++artworkToken;
    const value = id ? await store.getMediaArtwork(id) : null;
    if (token !== artworkToken) return;
    setArtwork(value && typeof URL.createObjectURL === 'function' ? URL.createObjectURL(new Blob([value.data], { type: value.mime })) : null);
  }

  function setArtwork(url) {
    if (artworkUrl) URL.revokeObjectURL?.(artworkUrl);
    artworkUrl = url;
    render(true);
  }

  const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(() => render(true)) : null;
  resize?.observe(container);
  const unsubscribe = store.subscribe(() => render());
  render(true);

  return {
    unmount() {
      unsubscribe();
      resize?.disconnect();
      stopClock();
      wheel.destroy();
      artworkToken += 1;
      if (artworkUrl) URL.revokeObjectURL?.(artworkUrl);
      artworkUrl = null;
      store.unwatch('media');
      headerActions?.replaceChildren();
      container.replaceChildren();
    },
  };
}

function vibrate(kind) {
  const navigatorRef = globalThis.navigator;
  if (navigatorRef && typeof navigatorRef.vibrate === 'function') navigatorRef.vibrate(kind === 'firm' ? 18 : 8);
}

function reduceMotion() {
  return globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true;
}

function ensureStylesheet(doc) {
  const href = new URL('../../css/pages/media.css', import.meta.url).href;
  if (doc.querySelector(`link[data-page-css="media"]`)) return;
  const link = doc.createElement('link');
  link.rel = 'stylesheet';
  link.href = href;
  link.dataset.pageCss = 'media';
  doc.head.appendChild(link);
}

function el(tag, className, children) {
  const node = document.createElement(tag);
  node.className = className;
  node.append(...children);
  return node;
}
