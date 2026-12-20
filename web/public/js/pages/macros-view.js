// DOM for the Macros grid: group headings, the key grid, the run strip and the fade in and out of
// keys when the catalog changes. Rules live in macros-grid.js, macros-sections.js, macros-runs.js and
// macros-icon.js. The controller passes the data in through update().
import { press } from '../ui/press.js';
import { macroGridSpec } from './macros-grid.js';
import { macroSections, planKeyChanges } from './macros-sections.js';
import { macroIconText, macroIconSizePx } from './macros-icon.js';
import { keyFeedback } from './macros-runs.js';
import { parseHexColor } from './macros-format.js';
import { MACROS_COPY } from './macros-copy.js';

const FADE_MS = 160;

// Builds an element with a class and child nodes or text. (The shared el() takes an options object.)
function mk(tag, className, children = []) {
  const node = globalThis.document.createElement(tag);
  node.className = className;
  node.append(...children);
  return node;
}

export function createMacroView({ onPress, doc = globalThis.document, win = globalThis.window }) {
  const timers = new Set();
  const later = (fn, ms) => {
    const handle = win.setTimeout(() => {
      timers.delete(handle);
      fn();
    }, ms);
    timers.add(handle);
  };
  const grid = mk('div', 'macro-grid');
  const spinnerLabel = mk('span', 'macro-strip-text');
  const strip = mk('div', 'macro-strip', [mk('span', 'macro-spinner', []), spinnerLabel]);
  strip.hidden = true;
  strip.setAttribute('role', 'status');
  const root = mk('div', 'macro-page', [grid, strip]);
  const keys = new Map();
  let keyIds = [];
  let leaving = [];

  function makeKey(macro) {
    const symbol = mk('span', 'macro-symbol', []);
    const image = mk('img', 'macro-symbol-img', []);
    image.alt = '';
    image.hidden = true;
    const label = mk('span', 'macro-label', []);
    const spinner = mk('span', 'macro-spinner', []);
    spinner.hidden = true;
    const confirmDot = mk('span', 'macro-dot macro-dot--confirm', []);
    const feedbackDot = mk('span', 'macro-dot macro-dot--feedback', []);
    feedbackDot.hidden = true;
    const node = mk('button', 'macro-key', [mk('span', 'macro-face', [symbol, image, spinner]), label, confirmDot, feedbackDot]);
    node.setAttribute('type', 'button');
    node.addEventListener('click', () => onPress(node.dataset.id));
    press(node);
    return { node, symbol, image, label, spinner, confirmDot, feedbackDot };
  }

  function paintKey(key, macro, state) {
    const { node, symbol, image, label, spinner, confirmDot, feedbackDot } = key;
    node.dataset.id = macro.id;
    const text = macroIconText(macro.icon, macro.label, macro.id);
    const title = macro.label || macro.id;
    const running = state.feedback === 'running';
    symbol.textContent = text;
    symbol.hidden = running || Boolean(state.iconUrl);
    symbol.style.setProperty('--sym', `${macroIconSizePx(text, state.keyPx)}px`);
    image.hidden = running || !state.iconUrl;
    if (state.iconUrl) image.setAttribute('src', state.iconUrl);
    spinner.hidden = !running;
    label.textContent = title;
    node.setAttribute('aria-label', macro.confirm ? `${title}, asks for confirmation` : title);
    node.disabled = !state.ready || running;
    node.classList.toggle('is-running', running);
    confirmDot.hidden = !macro.confirm;
    feedbackDot.hidden = state.feedback !== 'done' && state.feedback !== 'failed';
    feedbackDot.classList.toggle('is-failed', state.feedback === 'failed');
    const accent = parseHexColor(macro.color);
    if (accent) node.style.setProperty('--key-accent', accent);
    else node.style.removeProperty('--key-accent');
  }

  function update({ macros, runs, seen, now, ready, iconUrls, notice, measureWidth, measureHeight }) {
    const spec = macroGridSpec({ widthPx: measureWidth, heightPx: measureHeight });
    root.style.setProperty('--cols', String(spec.columns));
    root.style.setProperty('--key', `${spec.keySizePx}px`);
    root.style.setProperty('--gap', `${spec.gapPx}px`);
    const ids = macros.map((macro) => macro.id);
    const changes = planKeyChanges(keyIds, ids);
    for (const id of changes.leaving) {
      const key = keys.get(id);
      if (!key) continue;
      keys.delete(id);
      key.node.classList.add('is-leaving');
      leaving.push(key.node);
      later(() => {
        key.node.remove();
        leaving = leaving.filter((item) => item !== key.node);
      }, FADE_MS);
    }
    for (const id of changes.entering) {
      const macro = macros.find((item) => item.id === id);
      const key = makeKey(macro);
      keys.set(id, key);
      key.node.classList.add('is-entering');
      later(() => key.node.classList.remove('is-entering'), FADE_MS);
    }
    keyIds = ids;
    const byId = new Map(macros.map((macro) => [macro.id, macro]));
    const children = [];
    for (const section of macroSections(macros)) {
      if (section.group) children.push(mk('h2', 'macro-group', [section.group]));
      for (const macro of section.macros) {
        const key = keys.get(macro.id);
        paintKey(key, byId.get(macro.id), {
          ready,
          keyPx: spec.keySizePx,
          feedback: keyFeedback(runs, macro.id, seen, now),
          iconUrl: iconUrls.get(macro.id) ?? null,
        });
        children.push(key.node);
      }
    }
    grid.replaceChildren(...children, ...leaving);
    spinnerLabel.textContent = notice ? MACROS_COPY.running.replace('{label}', notice) : '';
    strip.hidden = !notice;
  }

  return {
    node: root,
    update,
    hasFeedbackOpen(runs, seen, now) {
      return keyIds.some((id) => {
        const feedback = keyFeedback(runs, id, seen, now);
        return feedback === 'done' || feedback === 'failed';
      });
    },
    destroy() {
      for (const handle of timers) win.clearTimeout(handle);
      timers.clear();
      root.replaceChildren();
    },
  };
}

