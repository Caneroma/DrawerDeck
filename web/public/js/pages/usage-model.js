// The Usage page as data. buildUsageModel turns the store state into:
//   structure  a string that changes only when the layout must be rebuilt (providers, groups,
//              windows, names). Values change on every tick and are patched in place.
//   cards      provider cards with their group and window slots, in display order
//   compact    providers shown as compact Not available rows, after the cards
//   values     every changing piece of text, state and width, keyed by slot (see usage-dom.js)
import {
  bannerLevel, clampPercent, groupLabelFor, isNotAvailable, lockRemainingSeconds, meterLevel,
  providerName, refreshDescription, sortProviders, statusLabel, statusTone, usedLabel,
  windowName, windowResetText,
} from './usage-format.js';
import { usageText } from './usage-text.js';

export function buildUsageModel({ usage, connection, locks = {}, nowMs, watchError = null }) {
  if (!usage) {
    return empty(watchError ? 'error' : 'empty');
  }
  const providers = Array.isArray(usage.providers) ? usage.providers : [];
  if (providers.length === 0) return empty('noProviders');

  const ready = connection === 'ready';
  const sorted = sortProviders(providers);
  const values = {};
  const cards = [];
  const compact = [];

  sorted.forEach((provider) => {
    const wait = lockRemainingSeconds(locks[provider.id], nowMs);
    if (isNotAvailable(provider)) {
      const key = `n${compact.length}`;
      compact.push({ key, id: provider.id, name: providerName(provider) });
      values[`${key}.message`] = provider.message?.trim() || usageText.notSetUp;
      values[`${key}.refresh-label`] = refreshDescription(wait, usageText.checkAgain);
      values[`${key}.refresh-disabled`] = !ready || wait > 0;
      return;
    }
    const key = `c${cards.length}`;
    const name = providerName(provider);
    const sourceGroups = (provider.groups ?? []).filter((group) => (group.windows ?? []).length > 0);
    const groups = sourceGroups.map((group, g) => ({
      key: `${key}.g${g}`,
      label: groupLabelFor(group.label, name),
      windows: group.windows.map((window, w) => ({ key: `${key}.g${g}.w${w}`, label: windowName(window) })),
    }));
    const hasWindows = groups.length > 0;
    cards.push({ key, id: provider.id, name, groups, hasWindows });

    values[`${key}.plan`] = provider.plan?.trim() ?? '';
    values[`${key}.plan-hidden`] = !(provider.plan?.trim());
    values[`${key}.status`] = statusLabel(provider.state);
    values[`${key}.tone`] = statusTone(provider.state);
    const banner = bannerText(provider);
    values[`${key}.banner`] = banner ?? '';
    values[`${key}.banner-hidden`] = banner === null;
    values[`${key}.banner-level`] = bannerLevel(provider.state);
    values[`${key}.refresh-label`] = refreshDescription(wait, usageText.refresh);
    values[`${key}.refresh-disabled`] = !ready || wait > 0;
    values[`${key}.nolimits-hidden`] = hasWindows || provider.state !== 'USAGE_STATE_OK';

    sourceGroups.forEach((group, g) => {
      group.windows.forEach((window, w) => {
        const slot = `${key}.g${g}.w${w}`;
        const limit = window.status === 'WINDOW_STATUS_LIMIT_REACHED';
        values[`${slot}.used`] = usedLabel(window.usedPercent);
        values[`${slot}.level`] = meterLevel(window.usedPercent, window.status);
        values[`${slot}.fill`] = clampPercent(window.usedPercent) / 100;
        values[`${slot}.reset`] = windowResetText(window, nowMs);
        values[`${slot}.reset-level`] = limit ? 'danger' : 'muted';
      });
    });
  });

  const structure = JSON.stringify({
    kind: 'ready',
    cards: cards.map((card) => ({
      key: card.key,
      id: card.id,
      name: card.name,
      groups: card.groups.map((group) => ({
        key: group.key,
        label: group.label,
        windows: group.windows.map((window) => [window.key, window.label]),
      })),
    })),
    compact: compact.map((item) => ({ key: item.key, id: item.id, name: item.name })),
  });
  return { kind: 'ready', structure, cards, compact, values };
}

function empty(kind) {
  const structure = JSON.stringify({ kind });
  return { kind, structure, cards: [], compact: [], values: {} };
}

// The banner under a card: the host's message, or a plain line for a stale reading.
function bannerText(provider) {
  if (provider.state === 'USAGE_STATE_OK') return null;
  const message = provider.message?.trim();
  if (message) return message;
  if (provider.state === 'USAGE_STATE_STALE') return usageText.staleFallback;
  return null;
}
