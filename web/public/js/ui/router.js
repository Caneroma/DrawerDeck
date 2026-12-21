// Hash router. `#/` opens Home, `#/<page>` opens a page full screen, `#/settings` opens the
// Settings sheet, and a `#pair=` fragment is never touched here: the connection core reads and
// removes it. An empty hash, an unknown page or a disabled page falls back to Home.

export const SETTINGS_ROUTE = 'settings';
export const HOME_HASH = '#/';

export function parseRoute(hash, enabledIds) {
  const text = typeof hash === 'string' ? hash : '';
  if (text.startsWith('#pair=')) return { kind: 'pair', page: null };
  const enabled = Array.isArray(enabledIds) ? enabledIds : [];
  const match = /^#\/([^/?]*)/.exec(text);
  const name = match ? match[1] : '';
  if (name === SETTINGS_ROUTE) return { kind: 'settings', page: null };
  if (name === '') return { kind: 'home', page: null };
  if (enabled.includes(name)) return { kind: 'page', page: name };
  return { kind: 'home', page: null };
}

export function routeHash(name) {
  return name ? `#/${name}` : HOME_HASH;
}
