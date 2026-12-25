// Which views of the Touchpad and Keyboard page are on show. Both allowed: the tablet shows the pad and the keyboard
// side by side (the page is marked `both`), and the phone shows the one chosen. Only one allowed: that one.
// Pure: tested in test/touch/views.test.js.
export function viewsOf(allowed, chosen) {
  const both = Boolean(allowed.touchpad && allowed.keyboard);
  const keys = Boolean(allowed.keyboard && (!allowed.touchpad || chosen === 1));
  return { both, keys };
}
