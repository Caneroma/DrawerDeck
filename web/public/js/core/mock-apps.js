// The pretended buttons of other programs (`?mock=1&mockState=obs | obs-live | obs-closed | obs-muted | docker | docker-project | docker-off |
// games`, docs/mockups/step-30): OBS (scenes, Record, Go live, Save the last minute, the mic and the camera), Docker (one tile for
// each container, a project's sheet) and Steam games (wide and square pictures). Invented names and pictures only: the pictures
// are simple shapes made here (GAME_ICONS, the bytes GetMacroIcon sends). The PC's words are the readings' own; the times are made up.

const at = (row, column) => ({ row, column });
const base = { description: "", group: "", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], control: "CONTROL_INFO", icon: "", color: "#52CDEB", infoOf: "", high: 1, wide: 1, acts: false };

// a game's picture: a gradient, a sun and a hill of its own (invented)
const ART = {
  moss: '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1B4A63"/><stop offset="1" stop-color="#4FD69A"/></linearGradient></defs><rect width="200" height="120" fill="url(#g)"/><circle cx="142" cy="44" r="20" fill="#FFBE55"/><path d="M0 96 Q48 58 98 86 T200 78 V120 H0Z" fill="#0D2D3F"/>',
  orbit: '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#40377C"/><stop offset="1" stop-color="#AC93FF"/></linearGradient></defs><rect width="200" height="120" fill="url(#g)"/><circle cx="100" cy="66" r="28" fill="#52CDEB"/><ellipse cx="100" cy="66" rx="50" ry="10" fill="none" stroke="#FFBE55" stroke-width="5" transform="rotate(-12 100 66)"/>',
  tide: '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5A2A35"/><stop offset="1" stop-color="#FF7A66"/></linearGradient></defs><rect width="200" height="120" fill="url(#g)"/><circle cx="64" cy="40" r="18" fill="#FFBE55"/><path d="M0 84 H200 V120 H0Z" fill="#35161E"/>',
  ridge: '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#274279"/><stop offset="1" stop-color="#52CDEB"/></linearGradient></defs><rect width="200" height="120" fill="url(#g)"/><path d="M0 92 L40 52 L70 78 L112 34 L150 72 L200 48 V120 H0Z" fill="#0B1120" opacity=".65"/>',
  ember: '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2E3B56"/><stop offset="1" stop-color="#FFBE55"/></linearGradient></defs><rect width="200" height="120" fill="url(#g)"/><path d="M0 40 L200 74" stroke="#0B1120" stroke-width="8"/><circle cx="30" cy="48" r="6" fill="#FF7A66"/><circle cx="92" cy="66" r="6" fill="#FF7A66"/>',
  paper: '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1B4C46"/><stop offset="1" stop-color="#4FD69A"/></linearGradient></defs><rect width="200" height="120" fill="url(#g)"/><rect x="48" y="40" width="34" height="50" fill="#EEF2FA" opacity=".85"/><rect x="88" y="26" width="34" height="64" fill="#FFBE55"/>',
};
/** The pictures of the games: { id: { mime, data } } as GetMacroIcon answers them (the mock store hands them out). */
export const GAME_ICONS = Object.fromEntries(Object.entries(ART).map(([id, body]) => [id, {
  mime: "image/svg+xml",
  data: new TextEncoder().encode(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 120" preserveAspectRatio="xMidYMid slice">${body}</svg>`),
}]));

const ROW_RUNNING = "INFO_TONE_GOOD";
const ROW_OFF = "INFO_TONE_LATER";

function obsMacros(now, closed, live, muted = false) {
  const app = (id, label, icon, color, place, wide) => ({ ...base, id, label, icon: `:${icon}`, color, acts: true, place: at(...place), wide, group: "Stream" });
  const scenes = {
    ...base, id: "scenes", label: "Scenes", icon: "", color: "#B094FF", control: "CONTROL_ONE_OF_A_FEW", place: at(0, 0), wide: 4, high: 1, group: "Stream",
    choices: [
      { id: 1, label: "Starting soon", icon: ":clock-clockwise" },
      { id: 2, label: "Game", icon: ":game-controller" },
      { id: 3, label: "Break", icon: ":coffee" },
      { id: 4, label: "Just talking", icon: ":chat-circle-dots" },
    ],
  };
  const macros = [
    scenes,
    app("record", "Record", "record", "#FF7A66", [1, 0], 1),
    app("live", "Live", "broadcast", "#FF7A66", [1, 1], 1),
    app("save", "Save the last minute", "clock-counter-clockwise", "#B094FF", [1, 2], 2),
    { ...base, id: "mic", label: "Mic in OBS", icon: ":microphone", color: "#4FD69A", control: "CONTROL_WHEEL", acts: true, place: at(2, 0), wide: 3, group: "Stream" },
    app("camera", "Camera", "video-camera", "#52CDEB", [2, 3], 1),
  ];
  // OBS closed: the first tile opens it (blue, with its words); every other one lies flat with its name only
  if (closed) macros.unshift({ ...base, id: "open-obs", label: "Open OBS", icon: ":app-window", color: "#74A6FF", acts: true, place: at(3, 0), wide: 2, group: "Stream" });
  const dim = closed ? { dimmed: true } : {};
  const reading = (extra) => ({ value: "", line: "", kind: "INFO_KIND_OK", atMs: now, ...dim, ...extra });
  const states = [
    { macroId: "scenes", state: closed ? "SWITCH_STATE_UNKNOWN" : "SWITCH_STATE_ON", chosen: closed ? undefined : 2, gone: [], info: closed ? { value: "OBS is closed", dimmed: true } : undefined },
    { macroId: "mic", state: closed ? "SWITCH_STATE_UNKNOWN" : "SWITCH_STATE_ON", value: closed ? undefined : 0.62, info: closed ? { value: "OBS is closed", dimmed: true } : { value: muted ? "Muted" : "62%", line: "Mic in OBS", kind: "INFO_KIND_OK", atMs: now, lit: !muted, ...(muted ? { tone: "INFO_TONE_FAILED" } : {}) } },
    { macroId: "record", info: reading(closed ? {} : { lit: true, startedMs: now - 761_000 }) },
    { macroId: "live", info: reading(closed ? {} : live
      ? { label: "Live", lit: true, startedMs: now - 5_048_000, ask: "Stop the stream?", askKey: "Stop", askLine: "Everyone stops seeing your screen." }
      : { label: "Go live", line: "Off", ask: "Go live now?", askKey: "Go live", askLine: "Everyone can see your screen then." }) },
    { macroId: "save", info: reading({}) },
    { macroId: "camera", info: reading({ line: closed ? "" : "Off" }) },
    ...(closed ? [{ macroId: "open-obs", info: { value: "", line: "OBS is closed", kind: "INFO_KIND_OK", atMs: now } }] : []),
  ];
  return { macros, states };
}

function dockerMacros(now, down) {
  const dim = down ? { dimmed: true } : {};
  const tile = (id, label, icon, color, place, info) => ({ ...base, id, label, icon: `:${icon}`, color, acts: true, place: at(...place), wide: 1, group: "Work", _info: info });
  const containers = [
    tile("blog", "Blog", "globe", "#52CDEB", [0, 0], { value: "", line: down ? "Docker is not running" : "Running, 3 h", lit: !down, ask: down ? "" : "Stop Blog?", askLine: "It stops working now. Its data stays.", ...dim }),
    tile("mail", "Mail test", "envelope-simple", "#FFBE55", [0, 1], { value: "", line: down ? "Docker is not running" : "Stopped by itself", tone: "INFO_TONE_WAITS", ...dim }),
    tile("old", "Old test", "flask", "#52CDEB", [0, 2], { value: "", line: down ? "Docker is not running" : "Stopped", ...dim }),
    tile("print", "Print server", "app-window", "#74A6FF", [0, 3], { value: "", line: down ? "Docker is not running" : "Starting", tone: "INFO_TONE_RUNNING", ...dim }),
  ];
  const project = {
    ...base, id: "web-shop", label: "web-shop", icon: ":folder", color: "#52CDEB", control: "CONTROL_INFO", place: at(1, 0), wide: 2, group: "Work", acts: false,
    _info: { value: "", line: down ? "Docker is not running" : "3 of 4 running", kind: "INFO_KIND_OK", atMs: now, ...dim, lit: !down, rowsTitle: "web-shop", rows: down ? [] : [
      { id: "web-api", title: "web-api", line: "Running, 3 h", tone: ROW_RUNNING, can: "ROW_CAN_STOP" },
      { id: "web-db", title: "web-db", line: "Running, 3 h", tone: ROW_RUNNING, can: "ROW_CAN_STOP" },
      { id: "cache", title: "cache", line: "Stopped", tone: ROW_OFF, can: "ROW_CAN_START" },
      { id: "worker", title: "worker", line: "Running, 3 h", tone: ROW_RUNNING, can: "ROW_CAN_STOP" },
      { id: "all:start", title: "Start all", line: "", tone: ROW_OFF, can: "ROW_CAN_START" },
      { id: "all:stop", title: "Stop all", line: "", tone: ROW_RUNNING, can: "ROW_CAN_STOP" },
    ] },
  };
  const macros = [...containers, project];
  const states = [...containers, project].map((m) => ({ macroId: m.id, info: m._info }));
  return { macros: macros.map(({ _info, _line, ...m }) => m), states };
}

function gamesMacros(now) {
  const game = (id, label, place, wide, info) => ({ ...base, id, label, icon: "", color: "#52CDEB", acts: true, place: at(...place), wide, group: "Games", iconHash: `h-${id}`, _info: info });
  const games = [
    game("moss", "Moss Keep", [0, 0], 2, { value: "", line: "Play", kind: "INFO_KIND_OK", atMs: now }),
    game("orbit", "Orbit Dash", [0, 2], 1, { value: "", line: "Update, 62%", kind: "INFO_KIND_OK", atMs: now, meter: 0.62 }),
    game("ridge", "Ridge Runner", [0, 3], 1, { value: "", line: "Play", kind: "INFO_KIND_OK", atMs: now }),
    game("tide", "Tidewright", [1, 0], 2, { value: "", line: "Playing", kind: "INFO_KIND_OK", atMs: now, lit: true, startedMs: now - 72_000 }),
    game("paper", "Paper Fort", [1, 2], 1, { value: "", line: "Not installed", kind: "INFO_KIND_OK", atMs: now, dimmed: true }),
    game("ember", "Ember Rail", [2, 0], 2, { value: "", line: "Starting", kind: "INFO_KIND_OK", atMs: now, tone: "INFO_TONE_WAITS" }),
  ];
  return { macros: games.map(({ _info, ...m }) => m), states: games.map((m) => ({ macroId: m.id, info: m._info })) };
}

/**
 * The pretended deck of one picture of step 30 (`name`), with its macros and states. `now` is the clock the times count from.
 * The pages are the groups: Stream (OBS), Work (Docker) and Games.
 */
export function appState(name, now = Date.now()) {
  if (name === "docker" || name === "docker-project") return dockerData(now, false);
  if (name === "docker-off") return dockerData(now, true);
  if (name === "games") return gamesData(now);
  return obsData(name, now);
}
function obsData(name, now) {
  const { macros, states } = obsMacros(now, name === "obs-closed", name !== "obs-live", name === "obs-muted");
  return { macros: { macros: macros.map(stripped), runs: [], states } };
}
function dockerData(now, down) {
  const { macros, states } = dockerMacros(now, down);
  return { macros: { macros: macros.map(stripped), runs: [], states } };
}
function gamesData(now) {
  const { macros, states } = gamesMacros(now);
  return { macros: { macros: macros.map(stripped), runs: [], states } };
}
function stripped(m) {
  const { _info, _line, ...rest } = m;
  return rest;
}

// Small squares for the step 42 logo pictures (mockState step42-logos): simple shapes of their own, no program's logo.
const pngOf = (base64) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
export const STEP42_LOGOS = Object.freeze({
  p1: { mime: "image/png", data: pngOf("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAMAAACdt4HsAAAAElBMVEX/emb/hXP/t6z/6uf/////qZz3dpnXAAAAV0lEQVRYw+3VOw6AMAwE0fiT+1+ZPgJrYRuKeb1HcmOvBQD/Fll9qgx5fve9bc6rhehn0hY5BFIJ1BAoJdATAgQIEHgTsC+SfRPtq2z/Bf8z+b8RAL64AOmADJ0I0idYAAAAAElFTkSuQmCC") },
  p2: { mime: "image/png", data: pngOf("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAMAAACdt4HsAAAAElBMVEV0pv+Arv+zz//p8f////+lxv+S1BQbAAAAV0lEQVRYw+3VOw6AMAwE0fiT+1+ZPgJrYRuKeb1HcmOvBQD/Fll9qgx5fve9bc6rhehn0hY5BFIJ1BAoJdATAgQIEHgTsC+SfRPtq2z/Bf8z+b8RAL64AOmADJ0I0idYAAAAAElFTkSuQmCC") },
  p3: { mime: "image/png", data: pngOf("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAMAAACdt4HsAAAAElBMVEVP1ppe2aOf6cjj+O////+O5b6VXW79AAAAV0lEQVRYw+3VOw6AMAwE0fiT+1+ZPgJrYRuKeb1HcmOvBQD/Fll9qgx5fve9bc6rhehn0hY5BFIJ1BAoJdATAgQIEHgTsC+SfRPtq2z/Bf8z+b8RAL64AOmADJ0I0idYAAAAAElFTkSuQmCC") },
  p4: { mime: "image/png", data: pngOf("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAMAAACdt4HsAAAAElBMVEX/vlX/xGP/3KL/9eT/////1ZJOqFJgAAAAV0lEQVRYw+3VOw6AMAwE0fiT+1+ZPgJrYRuKeb1HcmOvBQD/Fll9qgx5fve9bc6rhehn0hY5BFIJ1BAoJdATAgQIEHgTsC+SfRPtq2z/Bf8z+b8RAL64AOmADJ0I0idYAAAAAElFTkSuQmCC") },
  p5: { mime: "image/png", data: pngOf("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAMAAACdt4HsAAAAFVBMVEVSzeth0e2h5PTj9/z////k9/yQ3/Ih/AkZAAAAYElEQVRYw+3VOQ7AMAgFUbPY9z9ylDYL+g5Nink9I9HAGADwb+aRV9NNnl/5bDXn1YLlO2kLLwKuBGYRCCWQFQIECBDYCUQxP5VA+ya2r3L7L/Q/0/kb77c9Nn4jAHxxAGl/DK0IuzX4AAAAAElFTkSuQmCC") },
  p6: { mime: "image/png", data: pngOf("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAMAAACdt4HsAAAAElBMVEWsk/+znP/SxP/y7v/////Kuf8VCs14AAAAV0lEQVRYw+3VOw6AMAwE0fiT+1+ZPgJrYRuKeb1HcmOvBQD/Fll9qgx5fve9bc6rhehn0hY5BFIJ1BAoJdATAgQIEHgTsC+SfRPtq2z/Bf8z+b8RAL64AOmADJ0I0idYAAAAAElFTkSuQmCC") },
});
