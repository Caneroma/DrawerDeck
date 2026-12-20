// Loads a page stylesheet the first time its page (or a Settings row) needs it. The CSS is from
// this origin, so the content security policy allows it. Adding it again does nothing.
export function ensureStylesheet(href, doc = globalThis.document) {
  if (!doc || doc.head.querySelector(`link[data-deck-style="${href}"]`)) return;
  const link = doc.createElement('link');
  link.rel = 'stylesheet';
  link.href = href;
  link.setAttribute('data-deck-style', href);
  doc.head.appendChild(link);
}
