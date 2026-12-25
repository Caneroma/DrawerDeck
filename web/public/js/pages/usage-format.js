// Pure formatting and classification rules for the Usage page, including the refresh lock rules.
// No DOM here.

const MISSING_STATES = new Set(['USAGE_STATE_UNAVAILABLE', 'USAGE_STATE_AUTH_REQUIRED']);

export function clampPercent(value) {
  if (typeof value !== 'number' || Number.isNaN(value)) return 0;
  return Math.min(100, Math.max(0, value));
}

// "Resets in 1h 49m" and friends. Unknown and past times have their own words.

// The reset line for one window. A window at its limit says so first.

// "42.5% used" with one decimal, a trailing ".0" dropped, and the value kept between 0 and 100.

// "42s", "4m 12s" or "1h 05m" for whole seconds. Seconds are padded once minutes show.

// Accessible name for a refresh button. It says when the button is available again.

// Whole seconds left on a manual refresh lock, rounded up. Zero when the lock has passed.

// The dot colour for a provider's status: live, warn, off or muted.

// Colour band for a window: danger at the limit or from 90 percent, warn from 70 percent.

// Banner colour for a provider message.

// A provider with no windows and a missing or signed-out state is shown as a compact row.
export function isNotAvailable(provider) {
  const missing = MISSING_STATES.has(provider.state);
  return missing && !(provider.groups ?? []).some((group) => (group.windows ?? []).length > 0);
}

export function providerRow(provider) {
  return isNotAvailable(provider) ? 'compact' : 'card';
}

// Providers with data keep the host order; the compact rows move after them.
export function sortProviders(providers) {
  return providers
    .map((provider, index) => ({ provider, index, rank: providerRow(provider) === 'compact' ? 1 : 0 }))
    .sort((a, b) => a.rank - b.rank || a.index - b.index)
    .map((entry) => entry.provider);
}

// Ids a pull to refresh asks for: every provider shown as a card, with a non-blank id.

// The group label above a group's windows, in capitals, or null when there is none. A label that
// repeats the provider name adds nothing under the card title, so it is hidden.

// The name shown for a provider: its display name, then its id, then a plain word.
export function providerName(provider) {
  return String(provider.displayName ?? '').trim() || String(provider.id ?? '').trim() || 'Provider';
}

// The name shown for a window: its label, then its id, then "Usage".
export function windowName(window) {
  return String(window.label ?? '').trim() || String(window.id ?? '').trim() || 'Usage';
}
