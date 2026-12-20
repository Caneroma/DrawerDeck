// Pure rules that turn the store state into words and lists. No DOM here.
import { copy, t } from './copy.js';

export const DEFAULT_PAGE_IDS = Object.freeze(['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad']);

// level: 'live' (lime dot), 'warn' (amber dot), 'off' (red dot). The word always comes with it,
// so colour is never the only signal.
export function statusFor({ connection, rttMs = null }) {
  switch (connection) {
    case 'ready':
      return {
        level: 'live',
        label: rttMs === null || rttMs === undefined ? t('status.ready') : t('status.readyWithPing', { ms: rttMs }),
      };
    case 'reconnecting':
      return { level: 'warn', label: t('status.reconnecting') };
    case 'connecting':
      return { level: 'warn', label: t('status.connecting') };
    case 'pairing':
      return { level: 'warn', label: t('status.pairing') };
    case 'pending':
      return { level: 'warn', label: t('status.pending') };
    case 'failed':
      return { level: 'off', label: t('status.failed') };
    case 'offline':
      return { level: 'off', label: t('status.offline') };
    default:
      return { level: 'off', label: t('status.idle') };
  }
}

// The slim banner over the page. Null when no banner should show.
export function bannerFor({ connection, hostName }) {
  const host = hostName && hostName.trim() ? hostName.trim() : copy.app.unnamedPc;
  if (connection === 'reconnecting') return t('banner.reconnecting', { host });
  if (connection === 'offline') return t('banner.offline', { host });
  return null;
}

// Page ids to show, in the PC's order. Null layout (not received yet) means the default set.
export function pagesFromLayout(layout) {
  if (!Array.isArray(layout)) return [...DEFAULT_PAGE_IDS];
  return layout.filter((page) => page.enabled && DEFAULT_PAGE_IDS.includes(page.id)).map((page) => page.id);
}
