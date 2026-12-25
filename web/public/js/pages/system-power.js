// The Power group on the System page: Power off, Sleep and Restart. Each row opens a confirm sheet,
// and only the sheet's button sends the request. The group shows only when the PC granted scope 6
// (SCOPE_SYSTEM_POWER) to this device; otherwise it shows the plain hint.
import { systemText } from './system-text.js';

export const POWER_SCOPE = 'SCOPE_SYSTEM_POWER';
export const POWER_ACTIONS = Object.freeze(['POWER_ACTION_POWER_OFF', 'POWER_ACTION_SUSPEND', 'POWER_ACTION_RESTART']);

/** What the group shows for a state: paired once any scopes are known, granted when scope 6 is in them. */
export function powerSectionState(state) {
  const scopes = Array.isArray(state?.scopes) ? state.scopes : [];
  const granted = scopes.includes(POWER_SCOPE);
  return {
    visible: scopes.length > 0,
    granted,
    enabled: granted && state?.connection === 'ready',
  };
}

/** Confirm-sheet copy for an action, or null when the action is not one of the three. */
export function powerConfirmCopy(action) {
  return systemText.power.confirm[action] ?? null;
}

export function powerLabel(action) {
  return systemText.power.actions[action] ?? '';
}

/**
 * Builds the Power card once. `update(state)` changes only the disabled flags, so a row keeps its
 * focus while the page ticks. `onAction(action)` is called only after the confirm sheet's button.
 */
