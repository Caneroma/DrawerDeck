// The pairing screen. Shown until this browser has an identity. Every line is plain. The
// connection state is read from the store and updated in place, so typing is never lost.
import { el } from './dom.js';
import { copy } from './copy.js';
import { button } from './components.js';
import { fullscreenCapability, isStandalone, showHomeScreenHint } from './fullscreen.js';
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
  const submit = button({ label: copy.pair.submit, tone: 'accent', className: 'pair-submit', onClick: null, type: 'submit' });
  const form = el('form', { className: 'pair-form', attrs: { novalidate: true } },
    el('label', { className: 'field-label', attrs: { for: 'pair-link' }, text: copy.pair.linkLabel }),
    input,
    submit);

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
      unsubscribe();
    },
  };
}

function step(number, text) {
  return el('li', { className: 'step' }, el('span', { className: 'step-num', attrs: { 'aria-hidden': 'true' }, text: String(number) }), el('span', { className: 'step-text', text }));
}
