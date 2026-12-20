// Hash router. `#/<page>` opens a page, `#/settings` opens the Settings sheet, and a
// `#pair=` fragment is never touched here: the connection core reads and removes it.

export const SETTINGS_ROUTE = 'settings';

export function parseRoute(hash, enabledIds) {
  const text = typeof hash === 'string' ? hash : '';
  if (text.startsWith('#pair=')) return { kind: 'pair', page: null };
  const enabled = Array.isArray(enabledIds) ? enabledIds : [];
  const first = enabled[0] ?? null;
  const match = /^#\/([^/?]*)/.exec(text);
  const name = match ? match[1] : '';
  if (name === SETTINGS_ROUTE) return { kind: 'settings', page: null };
  if (name && enabled.includes(name)) return { kind: 'page', page: name };
  if (first === null) return { kind: 'none', page: null };
  return { kind: 'page', page: first };
}

export function routeHash(name) {
  return `#/${name}`;
}
