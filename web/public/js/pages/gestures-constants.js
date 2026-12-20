// Touchpad numbers. Each value is the one the Android app uses (ui/pages/input/TouchpadPage.kt,
// core/settings/InputSettings.kt), so the two clients feel the same.

export const TAP_TIMEOUT_MS = 350;
// Android's default touch slop is 8 dp. CSS pixels are dp on the web.
export const TOUCH_SLOP_PX = 8;
// One wheel notch per 40 px of two-finger travel.
export const SCROLL_NOTCH_PX = 40;
// A contact wider or taller than this is a palm and is ignored (browsers that report contact size).
export const PALM_CONTACT_PX = 32;
// Pointer moves and scrolls are merged and sent at most once per animation frame (about 60 a second).
export const SEND_FRAME_FALLBACK_MS = 16;

export const MIN_SENSITIVITY = 0.5;
export const MAX_SENSITIVITY = 2.5;
export const DEFAULT_SENSITIVITY = 1;
export const SENSITIVITY_STEP = 0.1;

/** Clamps to the supported range. NaN and infinite values fall back to the default. */
export function clampSensitivity(value) {
  if (!Number.isFinite(value)) return DEFAULT_SENSITIVITY;
  return Math.min(MAX_SENSITIVITY, Math.max(MIN_SENSITIVITY, value));
}
