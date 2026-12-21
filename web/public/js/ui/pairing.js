// The pairing screen. Shown until this browser has an identity. Every line is plain. The
// connection state is read from the store and updated in place, so typing is never lost.
import { el } from './dom.js';
import { copy } from './copy.js';
import { button } from './components.js';
import { fullscreenCapability, isStandalone, showHomeScreenHint } from './fullscreen.js';
import { HANDOFF_SETTLE_MS } from '../core/pair-handoff.js';
import { browserStorage, markCertificateNoteSeen, readCertificateNoteSeen } from '../core/persist.js';

const WAITING = new Set(['connecting', 'pairing', 'pending']);

export function buildPairing({
  store,
  doc = globalThis.document,
  win = globalThis,
  timers = globalThis,
  navigate = (link) => { globalThis.location.href = link; },
  storage = browserStorage(),
}) {
  const input = el('input', {
    className: 'input',
    attrs: { id: 'pair-link', type: 'text', inputmode: 'url', autocomplete: 'off', autocapitalize: 'off', spellcheck: 'false', placeholder: copy.pair.linkPlaceholder, 'aria-describedby': 'pair-status' },
  });
  const status = el('p', { className: 'pair-status', attrs: { id: 'pair-status', role: 'status' } });
  const error = el('p', { className: 'pair-error', attrs: { role: 'alert', hidden: true } });
  const handoffNote = el('p', { className: 'pair-note pair-handoff-note', attrs: { role: 'status' } });
  handoffNote.hidden = true;
  const openApp = el('a', { className: 'pair-open-app', text: copy.pair.openApp });
  openApp.hidden = true;
  const submit = button({ label: copy.pair.submit, tone: 'accent', className: 'pair-submit', onClick: null, type: 'submit' });
  const form = el('form', { className: 'pair-form', attrs: { novalidate: true } },
    el('label', { className: 'field-label', attrs: { for: 'pair-link' }, text: copy.pair.linkLabel }),
    input,
    submit);

  let handoffPhase = 'idle';
  let handoffTimer = null;
  let handoffListener = null;
  let handoffLink = null;

  function isHidden() {
    return doc.visibilityState === 'hidden' || doc.hidden === true;
  }

  function stopHandoffWindow() {
    if (handoffTimer !== null) {
      timers.clearTimeout(handoffTimer);
      handoffTimer = null;
    }
    if (handoffListener) {
      doc.removeEventListener('visibilitychange', handoffListener);
      handoffListener = null;
    }
  }

  function hideHandoff() {
    openApp.hidden = true;
    handoffNote.hidden = true;
    handoffNote.textContent = '';
  }

  function standDown() {
    if (handoffPhase !== 'settling') return;
    handoffPhase = 'stand-down';
    stopHandoffWindow();
    openApp.hidden = true;
    handoffNote.hidden = false;
    handoffNote.textContent = copy.pair.handoffStandDown;
  }

  function cancelHandoff() {
    if (handoffPhase === 'idle') return;
    handoffPhase = 'browser';
    stopHandoffWindow();
    hideHandoff();
  }

  function continueInBrowser() {
    if (handoffPhase !== 'settling') return;
    handoffPhase = 'browser';
    stopHandoffWindow();
    hideHandoff();
    try {
      Promise.resolve(store.pairFromLink(handoffLink)).catch(() => showError(copy.pair.linkNotRead));
    } catch {
      showError(copy.pair.linkNotRead);
    }
  }

  function startHandoff(handoff) {
    if (handoffPhase !== 'idle' || !handoff?.deckLink) return;
    handoffPhase = 'settling';
    handoffLink = handoff.deckLink;
    const settleMs = Number.isFinite(handoff.settleMs) ? handoff.settleMs : HANDOFF_SETTLE_MS;
    handoffNote.hidden = false;
    handoffNote.textContent = copy.pair.handoffOpening;
    openApp.hidden = false;
    openApp.setAttribute('href', handoffLink);
    handoffListener = () => {
      if (isHidden()) standDown();
    };
    doc.addEventListener('visibilitychange', handoffListener);
    navigate(handoffLink);
    if (handoffPhase !== 'settling') return;
    if (isHidden()) {
      standDown();
      return;
    }
    handoffTimer = timers.setTimeout(continueInBrowser, settleMs);
  }

  form.addEventListener('submit', (event) => {
    event.preventDefault();
    const value = input.value.trim();
    if (!value) {
      showError(copy.pair.linkEmpty);
      return;
    }
    showError(null);
    Promise.resolve()
      .then(() => store.pairFromLink(value))
      .catch(() => showError(copy.pair.linkNotRead));
  });

  function showError(message) {
    error.textContent = message || '';
    error.hidden = !message;
  }

  function render(state) {
    const waiting = WAITING.has(state.connection);
    submit.disabled = waiting;
    status.textContent = waiting ? copy.pair.waiting : '';
    if (state.error) {
      showError(state.error);
    } else if (!waiting && error.textContent === '' && state.connection === 'failed') {
      showError(copy.pair.failed);
    }
    if (state.pairHandoff) startHandoff(state.pairHandoff);
    else cancelHandoff();
  }

  const homeHint = showHomeScreenHint({
    supported: fullscreenCapability(doc).supported,
    standalone: isStandalone(win),
  })
    ? el('div', { className: 'pair-home-hint settings-card' },
        el('div', { className: 'row row--stack' },
          el('span', { className: 'row-label', text: copy.settings.fullScreenHomeHint }),
          el('span', { className: 'row-caption', text: copy.settings.fullScreenHomeBody })))
    : null;

  const showCertificateNote = !readCertificateNoteSeen(storage);
  if (showCertificateNote) markCertificateNoteSeen(storage);
  const certificateNote = showCertificateNote
    ? el('p', { className: 'pair-note pair-certificate-note', text: copy.pair.certificateNote })
    : null;

  const node = el('div', { className: 'pair' },
    el('img', { className: 'pair-mark', attrs: { src: 'icons/open-deck-64.png', alt: '', width: 56, height: 56 } }),
    el('h2', { className: 'pair-title', text: copy.pair.title }),
    el('p', { className: 'pair-intro', text: copy.pair.intro }),
    handoffNote,
    openApp,
    homeHint,
    el('ol', { className: 'steps' },
      step(1, copy.pair.stepOne),
      step(2, copy.pair.stepTwo),
      step(3, copy.pair.stepThree)),
    form,
    status,
    error,
    certificateNote);

  const unsubscribe = store.subscribe(() => render(store.getState()));
  render(store.getState());
  return {
    node,
    destroy() {
      stopHandoffWindow();
      unsubscribe();
    },
  };
}

function step(number, text) {
  return el('li', { className: 'step' }, el('span', { className: 'step-num', attrs: { 'aria-hidden': 'true' }, text: String(number) }), el('span', { className: 'step-text', text }));
}
