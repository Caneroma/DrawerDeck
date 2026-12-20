// Formatting and colour rules for the Macros page. Pure: tested in web/test/pages/macros-format.test.js.
// Port of the Android MacrosFormat.

const HEX_COLOR = /^#[0-9a-fA-F]{6}$/;

const STATUS = Object.freeze({
  MACRO_RUN_STATE_RUNNING: 'Running',
  MACRO_RUN_STATE_SUCCEEDED: 'Succeeded',
  MACRO_RUN_STATE_FAILED: 'Failed',
  MACRO_RUN_STATE_TIMED_OUT: 'Timed out',
});

export function formatDuration(ms) {
  const clamped = Math.max(0, ms);
  if (clamped < 60_000) return `${(clamped / 1000).toFixed(1)}s`;
  const minutes = Math.floor(clamped / 60_000);
  const seconds = Math.floor((clamped % 60_000) / 1000);
  return `${minutes}m ${String(seconds).padStart(2, '0')}s`;
}

export function statusLabel(state) {
  return STATUS[state] ?? 'Unknown';
}

export function isTerminal(state) {
  return state === 'MACRO_RUN_STATE_SUCCEEDED' || state === 'MACRO_RUN_STATE_FAILED' || state === 'MACRO_RUN_STATE_TIMED_OUT';
}

/** A strict #RRGGBB colour from the PC, or null for anything else. */
export function parseHexColor(hex) {
  if (typeof hex !== 'string') return null;
  const trimmed = hex.trim();
  return HEX_COLOR.test(trimmed) ? trimmed : null;
}
