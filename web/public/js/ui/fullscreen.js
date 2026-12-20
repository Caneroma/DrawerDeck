// Full screen capability. The pure rules are first; the DOM controller is at the bottom.

export function fullscreenCapability(doc) {
  if (doc && doc.fullscreenEnabled === true) return { supported: true, api: 'standard' };
  if (doc && doc.webkitFullscreenEnabled === true) return { supported: true, api: 'webkit' };
  return { supported: false, api: null };
}

export function fullscreenLabel({ supported, active }) {
  if (!supported) return null;
  return active ? 'Exit full screen' : 'Full screen';
}

// iPhone Safari has no full screen for web pages. An installed app (standalone) is already
// full screen, so the hint is only for a page open in a browser tab.
export function showHomeScreenHint({ supported, standalone }) {
  return !supported && !standalone;
}

// DOM controller for the full screen button. The button is hidden where the API is missing,
// and its label and icon follow the real state, including exits made with the Escape key.
export function bindFullscreenButton(button, doc = globalThis.document) {
  const capability = fullscreenCapability(doc);
  const isActive = () => Boolean(doc.fullscreenElement || doc.webkitFullscreenElement);

  function render() {
    const active = isActive();
    const label = fullscreenLabel({ supported: capability.supported, active });
    button.hidden = !capability.supported;
    if (label) {
      button.setAttribute('aria-label', label);
      button.setAttribute('title', label);
    }
    button.classList.toggle('is-active', active);
  }

  function toggle() {
    if (!capability.supported) return;
    if (isActive()) {
      const exit = doc.exitFullscreen || doc.webkitExitFullscreen;
      if (exit) exit.call(doc);
    } else {
      const root = doc.documentElement;
      const enter = root.requestFullscreen || root.webkitRequestFullscreen;
      if (enter) enter.call(root);
    }
  }

  button.addEventListener('click', toggle);
  doc.addEventListener('fullscreenchange', render);
  doc.addEventListener('webkitfullscreenchange', render);
  render();
  return { refresh: render };
}

// True when the page runs as an installed app (Home Screen or standalone window).
export function isStandalone(win = globalThis) {
  const nav = win.navigator || {};
  const query = win.matchMedia ? win.matchMedia('(display-mode: standalone)') : null;
  return Boolean((query && query.matches) || nav.standalone === true);
}
