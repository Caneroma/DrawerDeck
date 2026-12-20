// Touch-driven pull to refresh. Only starts when the scroller is at its top and the pull is
// downward. The spinner gives up after PULL_TIMEOUT_MS even if the refresh never settles.
import { el } from './dom.js';
import { pullDistance, shouldRefresh, pullPhase, PULL_TIMEOUT_MS } from './pull-math.js';
import { iconElement } from './icons-dom.js';
import { copy } from './copy.js';

export function attachPullToRefresh(scroller, { onRefresh }) {
  const indicator = el('div', { className: 'pull-indicator', attrs: { 'aria-hidden': 'true' } },
    iconElement('refresh', { className: 'icon pull-icon' }));
  scroller.prepend(indicator);
  let startY = null;
  let distance = 0;
  let refreshing = false;

  function setDistance(value) {
    distance = value;
    scroller.style.setProperty('--pull', `${value}px`);
    indicator.classList.toggle('is-visible', value > 0);
    indicator.classList.toggle('is-ready', shouldRefresh(value));
  }

  function onStart(event) {
    if (refreshing || scroller.scrollTop > 0) return;
    startY = event.touches[0].clientY;
  }

  function onMove(event) {
    if (startY === null) return;
    const raw = event.touches[0].clientY - startY;
    if (raw <= 0) {
      setDistance(0);
      return;
    }
    setDistance(pullDistance(raw));
  }

  async function onEnd() {
    if (startY === null) return;
    startY = null;
    if (!shouldRefresh(distance) || refreshing) {
      setDistance(0);
      return;
    }
    refreshing = true;
    indicator.classList.add('is-refreshing');
    scroller.setAttribute('aria-busy', 'true');
    const started = Date.now();
    const timeout = setTimeout(() => finish(), PULL_TIMEOUT_MS);
    function finish() {
      clearTimeout(timeout);
      if (!refreshing) return;
      refreshing = false;
      indicator.classList.remove('is-refreshing');
      scroller.removeAttribute('aria-busy');
      setDistance(0);
    }
    try {
      await onRefresh();
    } catch {
      // The page shows its own error. The spinner still ends below.
    }
    if (pullPhase({ refreshing, elapsedMs: Date.now() - started }) === 'refreshing') finish();
  }

  scroller.addEventListener('touchstart', onStart, { passive: true });
  scroller.addEventListener('touchmove', onMove, { passive: true });
  scroller.addEventListener('touchend', onEnd);
  scroller.addEventListener('touchcancel', onEnd);
  return {
    label: copy.pull.refreshing,
    detach() {
      scroller.removeEventListener('touchstart', onStart);
      scroller.removeEventListener('touchmove', onMove);
      scroller.removeEventListener('touchend', onEnd);
      scroller.removeEventListener('touchcancel', onEnd);
      indicator.remove();
    },
  };
}
