// The Power group on the System page: Power off, Sleep and Restart. Each row opens a confirm sheet,
// and only the sheet's button sends the request. The group shows only when the PC granted scope 6
// (SCOPE_SYSTEM_POWER) to this device; otherwise it shows the plain hint.
import { el } from '../ui/dom.js';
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
export function powerCardNode(ui, store) {
  const text = systemText.power;
  const rowButtons = new Map();
  const hint = el('p', { className: 'usage-muted', text: text.hint });
  const rows = el('div', { className: 'sys-power-actions' }, POWER_ACTIONS.map((action) => {
    const button = ui.button({ label: powerLabel(action), tone: 'neutral', onClick: () => openConfirm(action) });
    rowButtons.set(action, button);
    return button;
  }));
  const card = el('section', { className: 'card sys-card sys-power', attrs: { 'data-section': 'power' } },
    el('header', { className: 'sys-head' }, el('h2', { className: 'sys-label', text: text.title })),
    rows,
    hint);
  card.hidden = true;

  function openConfirm(action) {
    const copy = powerConfirmCopy(action);
    if (!copy) return;
    let sent = false;
    const body = el('div', { className: 'power-confirm' },
      el('p', { className: 'power-confirm-text', text: copy.body }),
      el('div', { className: 'power-confirm-actions' },
        ui.button({ label: text.cancel, tone: 'quiet', onClick: () => sheet.close() }),
        ui.button({
          label: copy.go,
          tone: 'accent',
          onClick: () => {
            if (sent) return;
            sent = true;
            sheet.close();
            store.systemPower(action).then((result) => {
              if (!result.ok) ui.toast(result.message || text.failed, 'error');
            });
          },
        })));
    const sheet = ui.openSheet({ title: copy.title, content: body, closeLabel: text.cancel });
  }

  function update(state) {
    const view = powerSectionState(state);
    card.hidden = !view.visible;
    rows.hidden = !view.granted;
    hint.hidden = view.granted;
    for (const button of rowButtons.values()) button.disabled = !view.enabled;
  }

  return { node: card, update };
}
