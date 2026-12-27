// Entry point. Mock mode (?mock=1) runs the UI on scripted data, and only over plain http, so a
// real session served by the PC never uses it.
import { mountShell } from './ui/shell.js';
import { watchHomeScreen } from './settings/home-screen.js';

// before anything else: the browser offers the install early, and Settings may open later
const homeScreen = watchHomeScreen();

// Start states for the screenshot harness (?mock=1&mockState=...). Mock mode only.
const MOCK_PRESETS = Object.freeze({
  unpaired: Object.freeze({ connection: 'idle', deviceId: null, hostId: null, hostName: null, layout: null }),
  offline: Object.freeze({ connection: 'offline' }),
  disconnected: Object.freeze({ connection: 'failed', connectWord: 'disconnected' }),
});

async function loadStore() {
  const params = new URLSearchParams(globalThis.location.search);
  const useMock = params.get('mock') === '1' && globalThis.location.protocol === 'http:';
  if (useMock) {
    const mock = await import('./core/mock-store.js');
    const name = params.get('mockState');
    const data = await import('./core/mock-data.js');
    const state = name === 'tiles' ? { macros: data.tilesMacros() }
      : name === 'tiles-signed-out' ? { macros: data.tilesMacros(), usage: data.signedOutUsage() }
      : name === 'tiles-quiet' ? { macros: data.tilesMacros(), media: data.quietMedia() }
      : name === 'limits' ? { macros: data.limitsMacros(), usage: data.limitsUsage() }
      : name === 'limits-states' ? { macros: data.limitsMacros(), usage: data.limitsStatesUsage() }
      : name === 'touch-off' ? { layout: data.touchOffLayout() }
      : ['talk', 'talk-kept', 'talk-lost', 'talk-small', 'talk-small-kept', 'talk-small-lost'].includes(name) || name?.startsWith('talk-mute') || name?.startsWith('talk-both')
        ? { macros: data.talkMacros(name), ...(name.endsWith('-offline') ? { connection: 'offline' } : {}) }
      : name === 'new-tiles' ? { macros: data.newTilesMacros() }
      : name?.startsWith('steps-') ? { macros: data.stepsMacros(name.startsWith('steps-many') ? data.MANY_STEPS : data.STREAM_STEPS) }
      : name?.startsWith('ring') || name === 'plain-long' ? data.ringState(name)
      : name?.startsWith('mic-') ? { macros: data.micMacros(name) }
      : name === 'timers' ? { ...data.timersMacros(), timersAt: performance.now() }
      : name === 'chat-steps-reload' ? data.chatReloadState()
      : name?.startsWith('chat-') ? data.chatWaitState(name)
      : name === 'alerts' ? { alerts: data.alertsList() }
      : name === 'alerts-quiet' ? { alerts: data.alertsList('quiet') }
      : name === 'alerts-sources' ? { alerts: data.alertsList('sources') }
      : name === 'row-full' ? { ...data.timersMacros(), alerts: data.alertsList(), chats: data.chatsList(), timersAt: performance.now() }
      : name === 'row-chats' ? { chats: data.chatsList(), ...data.timersMacros(), timersAt: performance.now() }
      : name === 'ask-alone' ? { alerts: null, chatAsks: data.asksList('ask'), chatAsksAt: performance.now(), connection: 'ready' }
      : name === 'ask-next' ? { alerts: null, chatAsks: data.asksList('ask-cmd'), chatAsksAt: performance.now(), connection: 'ready' }
      : name?.startsWith('ask') ? { alerts: data.alertsList(), chatAsks: data.asksList(name === 'ask-elsewhere' || name === 'ask-late' ? 'ask-cmd' : name), chatAsksAt: performance.now(), connection: name === 'ask-away' ? 'offline' : 'ready' }
      : (MOCK_PRESETS[name] ?? {});
    // a pretended ask that the PC ends while its sheet is open: Answered on the PC, or Too late
    const asksEnd = name === 'ask-elsewhere' ? [{ id: 'c1', outcome: 'ASK_ELSEWHERE', afterMs: 2500 }]
      : name === 'ask-late' ? [{ id: 'c1', outcome: 'ASK_TOO_LATE', afterMs: 2500 }] : [];
    // steps-run: a run of four steps; steps-fail: it stops at step 3 the first time; steps-notready: the steps cannot start
    const many = name?.startsWith('steps-many');
    const steps = name?.startsWith('steps-') ? { macroId: 'stream', names: many ? data.MANY_STEPS : data.STREAM_STEPS, failAt: name === 'steps-fail' ? 3 : name === 'steps-many-fail' ? 9 : 0, notReady: name.endsWith('notready'), stepMs: 2500 } : null;
    // ask-next: the next ask comes `after` ms (?after=) after each answer; a row check of the start of the row
    const asksNext = name === 'ask-next' ? [...data.asksList('ask-file').asks] : [];
    const nextAfterMs = Number(params.get('after') ?? 1000);
    // the mic's level: a voice (mic-hears), silence (mic-quiet), or none from an older PC (mic-old)
    const micVoice = name === 'mic-quiet' ? 'silent' : name === 'mic-old' ? 'none' : 'voice';
    const store = mock.createMockStore({ state, asksEnd, asksNext, nextAfterMs, steps, micVoice });
    globalThis.__mockStore = store;   // the screenshot and touch checks read what the page sent (mock mode only)
    return store;
  }
  const core = await import('./core/store.js');
  return core.createStore();
}

async function start() {
  const store = await loadStore();
  mountShell({ root: document.getElementById('app'), store, homeScreen });
  // Takes a #pair= link out of the address bar and restores a saved identity.
  store.init?.();
}

start();
