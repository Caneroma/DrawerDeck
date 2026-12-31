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
  loading: Object.freeze({ connection: 'connecting' }),
});

// The network, speed test and On air pictures (docs/mockups/step-25): the PC's pretended readings for each state (mock mode only).
function netAirState(name, data) {
  const now = Date.now();
  const HOUR = 3_600_000;
  switch (name) {
    case 'net-off': return { system: data.networkSystem({ down: 0, up: 0 }, now), network: data.networkReading({ state: 'NETWORK_STATE_OFFLINE', offlineSince: now - HOUR }) };
    case 'net-slow': return { network: data.networkReading({ state: 'NETWORK_STATE_SLOW', answerMs: 240 }) };
    case 'speed-idle': return { speedTest: data.speedIdle(now) };
    case 'speed-done': return { speedTest: data.speedDone(now) };
    case 'speed-first': return { speedTest: { ...data.speedIdle(now), last: [] } };
    case 'speed-metered': return { speedTest: { ...data.speedIdle(now), metered: true } };
    case 'speed-failed': return { speedTest: { ...data.speedIdle(now), phase: 'SPEED_PHASE_FAILED', words: 'The test did not finish. Try again.' } };
    case 'speed-noright': return { scopes: ['SCOPE_SYSTEM_READ', 'SCOPE_MACROS_READ'] };
    case 'internet': return { macros: data.internetMacros(now) };
    case 'air': return { macros: data.tilesMacros(), onAir: data.onAirSample('both', now) };
    case 'air-mic': return { macros: data.tilesMacros(), onAir: data.onAirSample('mic', now) };
    case 'air-camera': return { macros: data.tilesMacros(), onAir: data.onAirSample('camera', now) };
    case 'air-muted': return { macros: data.tilesMacros(), onAir: data.onAirSample('muted', now) };
    default: return {};
  }
}

// the mock's network readings move a little, 40 times in 1.6 s (mock mode only)
function wiggleNetwork(store) {
  const base = store.getState().system;
  let i = 0;
  const timer = setInterval(() => {
    i += 1;
    const wave = 0.8 + 0.2 * Math.sin(i * 0.9);
    store.setMockState({ system: { ...base, netRxBytesPerSec: base.netRxBytesPerSec * wave, netTxBytesPerSec: base.netTxBytesPerSec * (1.1 - wave / 2) } });
    if (i >= 40) clearInterval(timer);
  }, 40);
}

// the pictures of the buttons of other programs (docs/mockups/step-30): OBS, Docker and the games
const APP_PICTURES = ['obs', 'obs-live', 'obs-closed', 'obs-muted', 'docker', 'docker-project', 'docker-off', 'games'];

async function loadStore() {
  const params = new URLSearchParams(globalThis.location.search);
  const useMock = params.get('mock') === '1' && globalThis.location.protocol === 'http:';
  if (useMock) {
    const mock = await import('./core/mock-store.js');
    const name = params.get('mockState');
    // pretended data waits for no PC: only the picture of the loading screen keeps it
    if (name !== 'loading') document.querySelector('.ld')?.remove();
    const data = await import('./core/mock-data.js');
    const apps = await import('./core/mock-apps.js');
    const state = APP_PICTURES.includes(name) ? apps.appState(name)
      : name === 'tiles' ? { macros: data.tilesMacros() }
      : name === 'tiles-signed-out' ? { macros: data.tilesMacros(), usage: data.signedOutUsage() }
      : name === 'tiles-quiet' ? { macros: data.tilesMacros(), media: data.quietMedia() }
      : name === 'limits' ? { macros: data.limitsMacros(), usage: data.limitsUsage() }
      : name === 'limits-states' ? { macros: data.limitsMacros(), usage: data.limitsStatesUsage() }
      : name === 'row-four' ? { usage: data.rowFourUsage() }
      : name === 'row-claude' ? { usage: data.rowClaudeUsage() }
      : name === 'touch-off' ? { layout: data.touchOffLayout() }
      : name?.startsWith('step42-') ? data.step42State(name)
      : ['talk', 'talk-kept', 'talk-lost', 'talk-small', 'talk-small-kept', 'talk-small-lost'].includes(name) || name?.startsWith('talk-mute') || name?.startsWith('talk-both')
        ? { macros: data.talkMacros(name), ...(name.endsWith('-offline') ? { connection: 'offline' } : {}) }
      : name === 'new-tiles' ? { macros: data.newTilesMacros() }
      : name === 'follow' || name === 'not-allowed' ? { macros: data.followMacros() }
      : name === 'not-allowed-kinds' ? { macros: data.kindsMacros() }
      : name?.startsWith('conn-') ? data.connState(name)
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
    // conn-refused: the PC refuses OpenInfo with its words (the key shows them under it)
    const infoRefusal = name === 'conn-refused' ? 'Nothing to open' : null;
    Object.assign(state, netAirState(name, data));
    // the Discord pictures (docs/mockups/step-31): the Friends page with the Voice tile, its keys and the pretended Discord
    const voice = name ? (await import('./core/mock-voice.js')).voiceState(name) : null;
    if (voice) Object.assign(state, { macros: voice.macros, voice: voice.voice, ...(voice.alerts ? { alerts: voice.alerts } : {}) });
    const store = mock.createMockStore({ state, asksEnd, asksNext, nextAfterMs, steps, micVoice, infoRefusal, icons: { ...apps.GAME_ICONS, ...apps.STEP42_LOGOS }, voiceTalk: voice !== null });
    if (name?.startsWith('net')) wiggleNetwork(store);   // a few readings, so that the graphs have a line
    globalThis.__mockStore = store;   // the screenshot and touch checks read what the page sent (mock mode only)
    return store;
  }
  const core = await import('./core/store.js');
  return core.createStore();
}

async function start() {
  const store = await loadStore();
  const shell = mountShell({ root: document.getElementById('app'), store, homeScreen });
  // Takes a #pair= link out of the address bar and restores a saved identity.
  store.init?.();
  shell.started();
}

start();
