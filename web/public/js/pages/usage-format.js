// Pure formatting and classification rules for the Usage page. Ported from the Android
// UsageFormat and refresh lock rules so the two clients say the same things. No DOM here.

const LIVE_STATES = Object.freeze({
  USAGE_STATE_OK: 'Live',
  USAGE_STATE_STALE: 'Out of date',
  USAGE_STATE_AUTH_REQUIRED: 'Sign in needed',
  USAGE_STATE_UNAVAILABLE: 'Unavailable',
  USAGE_STATE_ERROR: 'Error',
});

const MISSING_STATES = new Set(['USAGE_STATE_UNAVAILABLE', 'USAGE_STATE_AUTH_REQUIRED']);

export function clampPercent(value) {
  if (typeof value !== 'number' || Number.isNaN(value)) return 0;
  return Math.min(100, Math.max(0, value));
}

// "Resets in 1h 49m" and friends. Unknown and past times have their own words.
export function resetCountdown(resetsAtMs, nowMs) {
  if (!(resetsAtMs > 0)) return 'Reset time unknown';
  const diff = resetsAtMs - nowMs;
  if (diff <= 0) return 'Resetting now';
  if (diff < 60_000) {
    const secs = Math.max(1, Math.floor((diff + 999) / 1_000));
    return `Resets in ${secs}s`;
  }
  if (diff < 3_600_000) return `Resets in ${Math.floor(diff / 60_000)}m`;
  if (diff < 86_400_000) {
    const hours = Math.floor(diff / 3_600_000);
    const minutes = Math.floor((diff % 3_600_000) / 60_000);
    return minutes === 0 ? `Resets in ${hours}h` : `Resets in ${hours}h ${minutes}m`;
  }
  const days = Math.floor(diff / 86_400_000);
  const hours = Math.floor((diff % 86_400_000) / 3_600_000);
  return hours === 0 ? `Resets in ${days}d` : `Resets in ${days}d ${hours}h`;
}

// The reset line for one window. A window at its limit says so first.
export function windowResetText(window, nowMs) {
  const countdown = resetCountdown(window.resetsAtMs, nowMs);
  if (window.status !== 'WINDOW_STATUS_LIMIT_REACHED') return countdown;
  return window.resetsAtMs > 0 ? `Limit reached · ${countdown}` : 'Limit reached';
}

// "42.5% used" with one decimal, a trailing ".0" dropped, and the value kept between 0 and 100.
export function usedLabel(usedPercent) {
  const formatted = clampPercent(usedPercent).toFixed(1).replace(/\.0$/, '');
  return `${formatted}% used`;
}

// "42s", "4m 12s" or "1h 05m" for whole seconds. Seconds are padded once minutes show.
export function countdown(seconds) {
  const total = Math.max(0, Math.floor(seconds) || 0);
  if (total < 60) return `${total}s`;
  if (total < 3_600) return `${Math.floor(total / 60)}m ${pad2(total % 60)}s`;
  return `${Math.floor(total / 3_600)}h ${pad2(Math.floor((total % 3_600) / 60))}m`;
}

// Accessible name for a refresh button. It says when the button is available again.
export function refreshDescription(remainingSeconds, action = 'Refresh') {
  return remainingSeconds <= 0 ? action : `${action}, available in ${countdown(remainingSeconds)}`;
}

// Whole seconds left on a manual refresh lock, rounded up. Zero when the lock has passed.
export function lockRemainingSeconds(untilMs, nowMs) {
  const remainingMs = (untilMs || 0) - nowMs;
  if (remainingMs <= 0) return 0;
  return Math.floor((remainingMs + 999) / 1_000);
}

export function statusLabel(state) {
  return LIVE_STATES[state] ?? 'Waiting';
}

// The dot colour for a provider's status: live, warn, off or muted.
export function statusTone(state) {
  if (state === 'USAGE_STATE_OK') return 'live';
  if (state === 'USAGE_STATE_STALE') return 'warn';
  if (MISSING_STATES.has(state) || state === 'USAGE_STATE_ERROR') return 'off';
  return 'muted';
}

// Colour band for a window: danger at the limit or from 90 percent, warn from 70 percent.
export function meterLevel(usedPercent, status) {
  const percent = clampPercent(usedPercent);
  if (status === 'WINDOW_STATUS_LIMIT_REACHED' || percent >= 90) return 'danger';
  if (percent >= 70) return 'warn';
  return 'normal';
}

// Banner colour for a provider message.
export function bannerLevel(state) {
  if (state === 'USAGE_STATE_STALE') return 'warn';
  if (MISSING_STATES.has(state) || state === 'USAGE_STATE_ERROR') return 'danger';
  return 'muted';
}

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
export function refreshTargets(providers) {
  return providers
    .filter((provider) => providerRow(provider) === 'card')
    .map((provider) => provider.id)
    .filter((id) => typeof id === 'string' && id.trim() !== '');
}

// The group label above a group's windows, in capitals, or null when there is none. A label that
// repeats the provider name adds nothing under the card title, so it is hidden.
export function groupLabelFor(groupLabel, providerName) {
  const label = String(groupLabel ?? '').trim();
  if (label === '') return null;
  if (label.toLowerCase() === String(providerName ?? '').trim().toLowerCase()) return null;
  return label.toUpperCase();
}

// The name shown for a provider: its display name, then its id, then a plain word.
export function providerName(provider) {
  return String(provider.displayName ?? '').trim() || String(provider.id ?? '').trim() || 'Provider';
}

// The name shown for a window: its label, then its id, then "Usage".
export function windowName(window) {
  return String(window.label ?? '').trim() || String(window.id ?? '').trim() || 'Usage';
}

function pad2(value) {
  return String(value).padStart(2, '0');
}
