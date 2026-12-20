// Extra Settings sections that belong to a page. The Settings sheet builds each entry's `build()`
// section and places it before About. Add a section by adding an entry here, not by editing settings.js.
import { el } from './dom.js';
import { toggle } from './components.js';
import { touchpadPrefs } from '../pages/touchpad-prefs.js';
import { ensureStylesheet } from '../pages/touchpad-style.js';
import { MIN_SENSITIVITY, MAX_SENSITIVITY, SENSITIVITY_STEP } from '../pages/gestures-constants.js';

const TEXT = Object.freeze({
  title: 'Touchpad',
  speed: 'Pointer speed',
  speedCaption: 'How far the pointer moves for each finger movement.',
  natural: 'Natural scrolling',
  naturalCaption: 'Content follows your fingers, as on a phone.',
});

function buildTouchpadSection() {
  ensureStylesheet('css/pages/touchpad.css');
  const prefs = touchpadPrefs.get();
  const readout = el('span', { className: 'tp-readout', text: `${prefs.sensitivity.toFixed(1)}x` });
  const slider = el('input', {
    className: 'tp-range',
    attrs: {
      type: 'range',
      min: MIN_SENSITIVITY,
      max: MAX_SENSITIVITY,
      step: SENSITIVITY_STEP,
      value: prefs.sensitivity,
      'aria-label': TEXT.speed,
    },
    on: {
      input: () => {
        const value = Number(slider.value);
        readout.textContent = `${value.toFixed(1)}x`;
        touchpadPrefs.set({ sensitivity: value });
      },
    },
  });
  const speedRow = el('div', { className: 'row row--stack' },
    el('div', { className: 'tp-speed-head' },
      el('span', { className: 'row-label', text: TEXT.speed }),
      readout),
    el('span', { className: 'row-caption', text: TEXT.speedCaption }),
    slider);
  const naturalRow = toggle({
    label: TEXT.natural,
    caption: TEXT.naturalCaption,
    checked: prefs.naturalScroll,
    onChange: (on) => touchpadPrefs.set({ naturalScroll: on }),
  });
  return el('section', { className: 'settings-group' },
    el('h3', { className: 'settings-label', text: TEXT.title }),
    el('div', { className: 'settings-card' }, speedRow, naturalRow));
}

export const settingsRows = Object.freeze([
  Object.freeze({ id: 'touchpad', build: buildTouchpadSection }),
]);
