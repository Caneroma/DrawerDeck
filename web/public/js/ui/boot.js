// Runs before the first paint (classic script in <head>, so the CSP needs no inline script).
// Applies the saved colour theme. An unknown or missing value leaves the default theme.
(function () {
  try {
    var saved = window.localStorage.getItem('open-deck-web.theme');
    if (saved && /^[a-z0-9-]{1,32}$/.test(saved)) {
      document.documentElement.setAttribute('data-theme', saved);
    }
  } catch (error) {
    // Storage can be blocked. The default theme is used.
  }
})();
