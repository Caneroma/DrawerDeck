// Entry point. Mock mode (?mock=1) runs the UI on scripted data, and only over plain http, so a
// real session served by the PC never uses it.
import { mountShell } from './ui/shell.js';
import { applyTheme, readStoredTheme } from './ui/theme.js';

// Start states for the screenshot harness (?mock=1&mockState=...). Mock mode only.
const MOCK_PRESETS = Object.freeze({
  unpaired: Object.freeze({ connection: 'idle', deviceId: null, hostId: null, hostName: null, layout: null }),
  offline: Object.freeze({ connection: 'offline' }),
});

async function loadStore() {
  const params = new URLSearchParams(globalThis.location.search);
  const useMock = params.get('mock') === '1' && globalThis.location.protocol === 'http:';
  if (useMock) {
    const mock = await import('./core/mock-store.js');
    return mock.createMockStore({ state: MOCK_PRESETS[params.get('mockState')] ?? {} });
  }
  const core = await import('./core/store.js');
  return core.createStore();
}

async function start() {
  applyTheme(readStoredTheme());
  const store = await loadStore();
  mountShell({ root: document.getElementById('app'), store });
  // Takes a #pair= link out of the address bar and restores a saved identity.
  store.init?.();
}

start();
