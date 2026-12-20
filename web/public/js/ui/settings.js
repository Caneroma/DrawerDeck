// The Settings sheet. The PC owns the pages, so they are read only here. The colour theme and
// full screen belong to this browser, so they change at once. Forget asks twice.
import { el } from './dom.js';
import { copy } from './copy.js';
import { PALETTES } from './palettes.js';
import { paletteFor, applyTheme, readStoredTheme } from './theme.js';
import { statusFor, pagesFromLayout } from './status.js';
import { dropdown } from './dropdown.js';
import { showHomeScreenHint, isStandalone, fullscreenLabel } from './fullscreen.js';
import { button } from './components.js';
import { settingsRows } from './settings-extra.js';

const PAGE_TITLES = { usage: 'Usage', system: 'System', macros: 'Macros', media: 'Media', keyboard: 'Keyboard', touchpad: 'Touchpad' };
const DOT_CLASS = { live: 'status-dot--live', warn: 'status-dot--warn', off: 'status-dot--off' };

// fullscreen: { supported, active, toggle() } from the shell's full screen controller.
export function buildSettings({ store, fullscreen, onForgotten }) {
  const section = (title, ...children) => el('section', { className: 'settings-group' },
    el('h3', { className: 'settings-label', text: title }),
    el('div', { className: 'settings-card' }, children));
  const row = (label, caption, control) => el('div', { className: 'row' },
    el('div', { className: 'row-text' }, el('span', { className: 'row-label', text: label }), caption ? el('span', { className: 'row-caption', text: caption }) : null),
    control || null);

  const connectionLine = el('span', { className: 'row-caption' });
  const nameLine = el('span', { className: 'row-caption' });
  const pagesLine = el('span', { className: 'row-caption' });
  const versionLine = el('span', { className: 'row-caption', text: copy.settings.versionUnknown });

  const themeMenu = dropdown({
    id: 'theme',
    label: copy.settings.colourTheme,
    options: PALETTES.map((p) => ({ id: p.id, label: p.name, swatches: [p.colours.bg, p.colours.surface, p.colours.text, p.colours.accent] })),
    selectedId: readStoredTheme(),
    onSelect: (id) => {
      applyTheme(id);
      themeLabel.textContent = paletteFor(id).name;
    },
  });
  const themeLabel = themeMenu.node.querySelector('.dropdown-value');
  themeLabel.textContent = paletteFor(readStoredTheme()).name;

  const forgetArea = el('div', { className: 'forget' });
  function renderForget(step) {
    forgetArea.replaceChildren();
    if (step === 'confirm') {
      forgetArea.append(
        el('p', { className: 'row-caption', text: copy.settings.forgetConfirm }),
        el('div', { className: 'button-row' },
          button({ label: copy.settings.forgetYes, tone: 'danger', onClick: () => { store.forget(); onForgotten?.(); } }),
          button({ label: copy.settings.forgetNo, tone: 'quiet', onClick: () => renderForget('idle') })));
      return;
    }
    forgetArea.append(button({ label: copy.settings.forget, tone: 'danger', onClick: () => renderForget('confirm') }));
  }
  renderForget('idle');

  const sections = [
    section(copy.settings.appearance,
      el('div', { className: 'row row--stack' },
        el('span', { className: 'row-label', text: copy.settings.colourTheme }),
        el('span', { className: 'row-caption', text: copy.settings.colourThemeHint }),
        el('div', { className: 'row-control' }, themeMenu.node))),
    section(copy.settings.connection,
      row(copy.settings.connectionState, null, connectionLine),
      row(copy.settings.pcName, null, nameLine)),
    section(copy.settings.pages,
      el('div', { className: 'row row--stack' }, pagesLine, el('span', { className: 'row-caption', text: copy.settings.pagesNote }))),
  ];
  if (fullscreen.supported) {
    const fsButton = button({
      label: fullscreenLabel({ supported: true, active: fullscreen.active }) ?? copy.settings.fullScreen,
      tone: 'neutral',
      onClick: () => fullscreen.toggle(),
    });
    sections.push(section(copy.settings.display, row(copy.settings.fullScreen, copy.settings.fullScreenCaption, fsButton)));
  } else if (showHomeScreenHint({ supported: false, standalone: isStandalone() })) {
    sections.push(section(copy.settings.display,
      el('div', { className: 'row row--stack' },
        el('span', { className: 'row-label', text: copy.settings.fullScreenHomeHint }),
        el('span', { className: 'row-caption', text: copy.settings.fullScreenHomeBody }))));
  }
  for (const extra of settingsRows) sections.push(extra.build());
  sections.push(section(copy.settings.about,
    row(copy.settings.version, null, versionLine),
    el('div', { className: 'row row--stack' }, forgetArea)));

  const node = el('div', { className: 'settings' }, sections);

  function update(state) {
    const status = statusFor(state);
    connectionLine.replaceChildren(el('span', { className: `status-dot ${DOT_CLASS[status.level]}`, attrs: { 'aria-hidden': 'true' } }), ` ${status.label}`);
    nameLine.textContent = state.hostName || copy.settings.notPaired;
    const pages = pagesFromLayout(state.layout).map((id) => PAGE_TITLES[id] ?? id);
    pagesLine.textContent = pages.length > 0 ? pages.join(', ') : copy.settings.notPaired;
    forgetArea.hidden = !state.deviceId;
  }

  function loadVersion() {
    fetch('version.json', { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : null))
      .then((data) => {
        versionLine.textContent = data && typeof data.version === 'string' ? data.version : copy.settings.versionUnknown;
      })
      .catch(() => {
        versionLine.textContent = copy.settings.versionUnknown;
      });
  }

  return { node, update, loadVersion };
}
