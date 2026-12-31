// Scripted data for the mock store: the same shapes the codec produces, with plausible values.
// Used by UI tests and the screenshot harness. Nothing here comes from a real PC.

import { DEFAULT_LAYOUT } from "./layout.js";
import { shownAlerts } from "../deck/alert-words.js";

const ALL_SCOPES = [
  "SCOPE_USAGE_READ",
  "SCOPE_SYSTEM_READ",
  "SCOPE_MACROS_READ",
  "SCOPE_MACROS_RUN",
  "SCOPE_INPUT_CONTROL",
];

export function sampleUsage(now = Date.now()) {
  return {
    fetchedAtMs: now,
    providers: [
      {
        id: "claude",
        displayName: "Claude",
        state: "USAGE_STATE_OK",
        message: "",
        groups: [
          {
            id: "plan",
            label: "Plan",
            windows: [
              {
                id: "five_hour",
                label: "5-hour",
                kind: "WINDOW_KIND_FIVE_HOUR",
                usedPercent: 42.5,
                resetsAtMs: now + 6_540_000,
                status: "WINDOW_STATUS_OK",
              },
              {
                id: "weekly",
                label: "Weekly",
                kind: "WINDOW_KIND_WEEKLY",
                usedPercent: 71,
                resetsAtMs: now + 259_200_000,
                status: "WINDOW_STATUS_OK",
              },
            ],
          },
        ],
        updatedAtMs: now - 40_000,
        nextRefreshAtMs: now + 260_000,
        plan: "Pro",
      },
      {
        id: "opencode",
        displayName: "OpenCode Go",
        state: "USAGE_STATE_STALE",
        message: "Showing the last reading.",
        groups: [
          {
            id: "usage",
            label: "Usage",
            windows: [
              {
                id: "rolling",
                label: "5-hour",
                kind: "WINDOW_KIND_FIVE_HOUR",
                usedPercent: 88,
                resetsAtMs: now + 3_600_000,
                status: "WINDOW_STATUS_OK",
              },
            ],
          },
        ],
        updatedAtMs: now - 900_000,
        nextRefreshAtMs: now + 120_000,
        plan: "",
      },
      {
        id: "codex",
        displayName: "Codex",
        state: "USAGE_STATE_OK",
        message: "",
        groups: [{ id: "codex", label: "Codex", windows: [
          { id: "primary", label: "5 hours", kind: "WINDOW_KIND_FIVE_HOUR", usedPercent: 35, resetsAtMs: now + 3 * 3_600_000, status: "WINDOW_STATUS_OK" },
          { id: "secondary", label: "This week", kind: "WINDOW_KIND_WEEKLY", usedPercent: 20, resetsAtMs: now + 4 * 86_400_000, status: "WINDOW_STATUS_OK" },
        ] }],
        updatedAtMs: now - 30_000,
        nextRefreshAtMs: now + 270_000,
        plan: "",
      },
      {
        id: "antigravity",
        displayName: "Antigravity",
        state: "USAGE_STATE_AUTH_REQUIRED",
        message: "Sign in to Antigravity on the PC to see usage.",
        groups: [],
        updatedAtMs: 0,
        nextRefreshAtMs: 0,
        plan: "",
      },
    ],
  };
}

/** The pretended usage of the AI limits pictures (`?mock=1&mockState=limits`): OpenCode Go has its three limits (5 hours, Week,
 *  Month) and Claude its two; the pictures of the words and the times ("1 h 48 min", "2 days") use these numbers. */
export function limitsUsage(now = Date.now()) {
  const usage = sampleUsage(now);
  const window = (id, label, kind, usedPercent, resetsAtMs) => ({ id, label, kind, usedPercent, resetsAtMs, status: "WINDOW_STATUS_OK" });
  return {
    ...usage,
    providers: usage.providers.map((provider) => {
      if (provider.id === "claude") return { ...provider, updatedAtMs: now - 20_000, groups: [{ id: "plan", label: "Plan", windows: [
        window("five_hour", "5-hour", "WINDOW_KIND_FIVE_HOUR", 43, now + 108 * 60_000),
        window("weekly", "Weekly", "WINDOW_KIND_WEEKLY", 71, now + 2 * 86_400_000 + 5 * 3_600_000),
      ] }] };
      if (provider.id === "opencode") return { ...provider, state: "USAGE_STATE_OK", message: "", updatedAtMs: now - 20_000, groups: [{ id: "usage", label: "Usage", windows: [
        window("rolling", "5-hour", "WINDOW_KIND_FIVE_HOUR", 92, now + 59 * 60_000),
        window("weekly", "Weekly", "WINDOW_KIND_WEEKLY", 38, now + 4 * 86_400_000),
        window("monthly", "Monthly", "WINDOW_KIND_MONTHLY", 12, now + 12 * 86_400_000),
      ] }] };
      return provider;
    }),
  };
}

/** The pretended usage of the row pictures with all four programs signed in (`?mockState=row-four`): Antigravity has numbers too. */
export function rowFourUsage(now = Date.now()) {
  const usage = sampleUsage(now);
  const window = (id, label, kind, usedPercent, resetsAtMs) => ({ id, label, kind, usedPercent, resetsAtMs, status: "WINDOW_STATUS_OK" });
  return {
    ...usage,
    providers: usage.providers.map((provider) => provider.id !== "antigravity" ? provider : { ...provider, state: "USAGE_STATE_OK", message: "", updatedAtMs: now - 20_000, nextRefreshAtMs: now + 120_000, groups: [{ id: "gemini", label: "Gemini", windows: [
      window("five_hour", "5-hour", "WINDOW_KIND_FIVE_HOUR", 46, now + 3 * 3_600_000 + 20 * 60_000),
      window("weekly", "Weekly", "WINDOW_KIND_WEEKLY", 12, now + 4 * 86_400_000),
    ] }] }),
  };
}

/** The pretended usage of the row pictures with Claude alone signed in (`?mockState=row-claude`): the others are not signed in. */
export function rowClaudeUsage(now = Date.now()) {
  const usage = sampleUsage(now);
  return {
    ...usage,
    providers: usage.providers.map((provider) => provider.id === "claude" ? provider : { ...provider, state: "USAGE_STATE_AUTH_REQUIRED", message: `Sign in to ${provider.displayName} on the PC.`, groups: [], updatedAtMs: 0, nextRefreshAtMs: 0 }),
  };
}

/** The pretended usage of the states of the AI limits tile (`?mock=1&mockState=limits-states`): Claude has one limit alone, at 100%
 *  with 23 h 59 min to its reset; OpenCode Go's numbers are 40 minutes old (grey, no time); Antigravity has two groups, and one of
 *  its periods has no reset time (its place stays empty). */
export function limitsStatesUsage(now = Date.now()) {
  const MIN = 60_000, HOUR = 3_600_000;
  const window = (id, label, kind, usedPercent, resetsAtMs) => ({ id, label, kind, usedPercent, resetsAtMs, status: "WINDOW_STATUS_OK" });
  const base = sampleUsage(now);
  return {
    ...base,
    providers: [
      { ...base.providers[0], state: "USAGE_STATE_OK", message: "", updatedAtMs: now - 20_000, groups: [{ id: "plan", label: "Plan", windows: [
        window("five_hour", "5-hour", "WINDOW_KIND_FIVE_HOUR", 100, now + 23 * HOUR + 59 * MIN),
      ] }] },
      { ...base.providers[1], state: "USAGE_STATE_OK", message: "", updatedAtMs: now - 40 * MIN, groups: [{ id: "usage", label: "Usage", windows: [
        window("rolling", "5-hour", "WINDOW_KIND_FIVE_HOUR", 92, now + 58 * MIN),
        window("weekly", "Weekly", "WINDOW_KIND_WEEKLY", 38, now + 3 * 86_400_000),
        window("monthly", "Monthly", "WINDOW_KIND_MONTHLY", 12, now + 11 * 86_400_000),
      ] }] },
      { ...base.providers[2], state: "USAGE_STATE_OK", message: "", updatedAtMs: now - 20_000, groups: [
        { id: "gemini", label: "Gemini", windows: [
          window("five_hour", "5-hour", "WINDOW_KIND_FIVE_HOUR", 46, now + 3 * HOUR + 20 * MIN),
          window("weekly", "Weekly", "WINDOW_KIND_WEEKLY", 12, 0),
        ] },
        { id: "claude", label: "Claude", windows: [
          window("weekly", "Weekly", "WINDOW_KIND_WEEKLY", 58, now + 2 * 86_400_000),
        ] },
      ] },
    ],
  };
}

/** The pretended deck of the AI limits pictures: the three services as 2 by 1 tiles, with buttons beside them. */
export function limitsMacros(now = Date.now()) {
  const base = tilesMacros(now);
  const at = (row, column) => ({ row, column });
  const tile = (id, label, control, place) => ({ ...base.macros[0], id, label, icon: ":sparkle", color: "#B094FF", control: "CONTROL_LIMITS", limitsOf: control, place: at(...place), wide: 2, high: 1, isSwitch: false, onWord: "", offWord: "", group: "Everyday" });
  const keep = base.macros.filter((m) => m.group === "Everyday" && m.id !== "vol" && m.id !== "mic" && m.id !== "yt" && m.id !== "night" && m.id !== "notes");
  return {
    macros: [
      tile("claude", "AI limits", "claude", [0, 0]),
      tile("opencode", "AI limits", "opencode", [0, 2]),
      tile("antigravity", "AI limits", "antigravity", [1, 0]),
      ...keep.map((m) => (m.id === "web" ? { ...m, place: at(1, 2) } : m.id === "files" ? { ...m, place: at(1, 3) } : m.id === "lock" ? { ...m, place: at(2, 2) } : m.id === "mail" ? { ...m, place: at(2, 3) } : m.id === "shot" ? { ...m, place: at(2, 0) } : m)),
    ],
    runs: [],
    states: [],
  };
}

/** The page layout of the PC with the Touchpad switched off (`?mock=1&mockState=touch-off`): no touchpad and no keyboard page. */
export function touchOffLayout() {
  return DEFAULT_LAYOUT.map((page) => (page.id === "touchpad" || page.id === "keyboard" ? { ...page, enabled: false } : { ...page }));
}

/** The pretended usage with Claude not signed in on the PC: the AI limits tile shows its words, not numbers. */
export function signedOutUsage(now = Date.now()) {
  const usage = sampleUsage(now);
  return {
    ...usage,
    providers: usage.providers.map((provider) => provider.id === "claude"
      ? { ...provider, state: "USAGE_STATE_AUTH_REQUIRED", message: "Sign in to Claude on the PC.", groups: [], updatedAtMs: 0, nextRefreshAtMs: 0 }
      : provider),
  };
}

export function sampleSystem(now = Date.now()) {
  return {
    timestampMs: now,
    hostname: "studio-pc",
    osName: "Windows 11",
    uptimeSecs: 93_600,
    cpuUsagePercent: 23.4,
    memoryUsedBytes: 11_400_000_000,
    memoryTotalBytes: 32_000_000_000,
    gpuUsagePercent: 38,
    gpuMemoryUsedBytes: 3_100_000_000,
    gpuMemoryTotalBytes: 8_000_000_000,
    netRxBytesPerSec: 5_000_000,   // 40 Mbit/s
    netTxBytesPerSec: 500_000,     // 4 Mbit/s
    sensors: [
      { id: "cpu-temp", label: "CPU Package", group: "CPU", kind: "SENSOR_KIND_TEMPERATURE_C", value: 61 },
      { id: "gpu-temp", label: "GPU Core", group: "GPU", kind: "SENSOR_KIND_TEMPERATURE_C", value: 54 },
      { id: "cpu-fan", label: "CPU Fan", group: "Cooling", kind: "SENSOR_KIND_FAN_RPM", value: 1180 },
      { id: "cpu-power", label: "CPU Power", group: "CPU", kind: "SENSOR_KIND_POWER_W", value: 48.2 },
    ],
    disks: [
      { mount: "C:", totalBytes: 1_000_000_000_000, usedBytes: 612_000_000_000 },
      { mount: "D:", totalBytes: 2_000_000_000_000, usedBytes: 1_140_000_000_000 },
    ],
    // a laptop on battery
    power: {
      processorWatts: 14.2,
      graphicsAsleep: false,
      battery: { percent: 62, state: "BATTERY_STATE_DISCHARGING", watts: 18.4, secondsLeft: 4800, healthPercent: 88 },
    },
  };
}

export function sampleMacros(now = Date.now()) {
  return {
    macros: [
      { id: "open-docs", label: "Open docs", description: "Opens the docs folder", group: "Work", icon: "D", color: "#5EEAD4", confirm: false, place: { row: 0, column: 0 }, tabletPlace: { row: 0, column: 0 }, wide: 1, high: 1 },
      { id: "standup", label: "Standup", description: "Starts the call", group: "Work", icon: "S", color: "#A78BFA", confirm: false, place: { row: 0, column: 1 }, tabletPlace: { row: 0, column: 1 }, wide: 1, high: 1 },
      { id: "lock", label: "Lock PC", description: "Locks the screen", group: "", icon: "L", color: "#FBBF24", confirm: false, place: { row: 0, column: 0 }, tabletPlace: { row: 0, column: 0 }, wide: 1, high: 1 },
      { id: "restart", label: "Restart", description: "Restarts the PC", group: "", icon: "R", color: "#F87171", confirm: true, place: { row: 0, column: 1 }, tabletPlace: { row: 0, column: 1 }, wide: 2, high: 1 },
    ],
    runs: [
      {
        runId: "run-1",
        macroId: "open-docs",
        macroLabel: "Open docs",
        state: "MACRO_RUN_STATE_SUCCEEDED",
        exitCode: 0,
        startedAtMs: now - 60_000,
        finishedAtMs: now - 59_500,
        outputTail: "",
        error: "",
      },
    ],
  };
}

// The pretended decks of the tiles pictures (`?mock=1&mockState=tiles`, docs/features/tiles.md). "Everyday" is the deck of
// the approved mock-up (docs/mockups/step-23) at the same places, without its timer, Music and AI limits, which come later.
// "Sizes" has one button of each size with long names, a running button with its time, a switch whose name needs two lines,
// a slider, a one of a few with 3 outputs. "Media" has the Music tile, the AI limits tile, two buttons and a wheel.
export function tilesMacros(now = Date.now()) {
  const at = (row, column) => ({ row, column });
  const button = (id, label, icon, color, place, wide = 1, high = 1, extra = {}) => ({
    id, label, description: "", group: "", icon: `:${icon}`, color, confirm: false, iconHash: "", isSwitch: false,
    onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, control: "CONTROL_BUTTON",
    blind: false, choices: [], place: at(...place), wide, high, ...extra,
  });
  const lamp = (id, label, icon, color, place, extra = {}) =>
    button(id, label, icon, color, place, 1, 1, { isSwitch: true, onWord: "On", offWord: "Off", ...extra });
  const level = (id, label, icon, color, place, control, wide) => button(id, label, icon, color, place, wide, 1, { control });
  const macros = [
    lamp("mic", "Mic", "microphone", "#4FD69A", [0, 0], { wide: 2, warnWhenOff: true }),
    button("web", "Browser", "globe", "#74A6FF", [0, 2]),
    button("files", "Files", "folder", "#FFBE55", [0, 3]),
    button("yt", "YouTube", "youtube-logo", "#FF7A66", [1, 0]),
    lamp("night", "Night light", "moon", "#B094FF", [1, 1]),
    level("vol", "Game volume", "game-controller", "#52CDEB", [2, 0], "CONTROL_WHEEL", 2),
    button("notes", "Notes", "note-pencil", "#52CDEB", [2, 2]),
    button("lock", "Lock PC", "lock-simple", "#74A6FF", [3, 2]),
    button("mail", "Mail", "envelope-simple", "#74A6FF", [3, 3]),
    button("code", "Visual Studio Code", "code", "#B094FF", [0, 0], 1, 1, { group: "Sizes" }),
    button("whatsapp", "WhatsApp Web", "chat-circle-dots", "#4FD69A", [0, 1], 2, 1, { group: "Sizes" }),
    button("sync", "Sync calendar", "arrow-clockwise", "#74A6FF", [0, 3], 1, 1, { group: "Sizes" }),
    button("rog", "ROG Control Center", "desktop-tower", "#FF7A66", [1, 0], 2, 2, { group: "Sizes" }),
    button("record", "Bildschirmaufnahme", "record", "#FF7A66", [1, 2], 1, 1, { group: "Sizes" }),
    button("photos", "Backup photos", "floppy-disk", "#74A6FF", [1, 3], 1, 1, { group: "Sizes" }),
    button("shot", "Screenshot", "camera", "#FFBE55", [1, 2]),
    { ...lamp("dnd", "Do not disturb", "bell-slash", "#FFBE55", [3, 3]), group: "Sizes" },
    { ...level("bright", "Brightness", "sparkle", "#FFBE55", [2, 2], "CONTROL_SLIDER", 2), group: "Sizes" },
    {
      ...level("output", "Output", "speaker-high", "#52CDEB", [3, 0], "CONTROL_ONE_OF_A_FEW", 3),
      group: "Sizes",
      choices: [
        { id: 1, label: "Speakers", icon: ":speaker-high" },
        { id: 2, label: "Headphones", icon: ":headphones" },
        { id: 3, label: "Monitor", icon: ":desktop-tower" },
      ],
    },
    button("present", "Presentation mode", "play", "#4FD69A", [4, 0], 4, 1, { group: "Sizes" }),
    button("movie", "Movie night", "video-camera", "#B094FF", [5, 0], 4, 2, { group: "Sizes" }),
    // "Media": the Music tile and the AI limits tile, with two buttons and a wheel beside them
    button("now", "Music", "music-notes", "#52CDEB", [0, 0], 4, 2, { control: "CONTROL_MUSIC", group: "Media" }),
    button("limits", "AI limits", "gauge", "#B094FF", [2, 0], 2, 1, { control: "CONTROL_LIMITS", limitsOf: "claude", group: "Media" }),
    button("lights", "Lights", "sparkle", "#FFBE55", [2, 2], 1, 1, { group: "Media" }),
    button("fan", "Fan", "moon", "#4FD69A", [2, 3], 1, 1, { group: "Media" }),
    { ...level("pads", "Pads volume", "headphones", "#52CDEB", [3, 0], "CONTROL_WHEEL", 2), group: "Media" },
  ];
  for (const m of macros) if (!m.group) m.group = "Everyday";
  const states = [
    { macroId: "mic", state: "SWITCH_STATE_ON", sinceMs: 0, closedAtMs: 0, opening: false },
    { macroId: "night", state: "SWITCH_STATE_OFF", sinceMs: 0, closedAtMs: 0, opening: false },
    { macroId: "vol", state: "SWITCH_STATE_ON", value: 0.8 },
    { macroId: "bright", state: "SWITCH_STATE_ON", value: 0.6 },
    { macroId: "output", state: "SWITCH_STATE_ON", chosen: 2, gone: [] },
    { macroId: "photos", state: "SWITCH_STATE_ON", sinceMs: now - 2_664_000, closedAtMs: 0, opening: false },
    { macroId: "dnd", state: "SWITCH_STATE_OFF", sinceMs: 0, closedAtMs: 0, opening: false },
    { macroId: "pads", state: "SWITCH_STATE_ON", value: 0.5 },
  ];
  // a run that starts with the page and ends by itself after a moment, as a run of the PC does: "Sync calendar" fails
  const runs = [{
    runId: "tiles-sync", macroId: "sync", macroLabel: "Sync calendar", state: "MACRO_RUN_STATE_RUNNING", exitCode: null,
    startedAtMs: now, finishedAtMs: 0, outputTail: "", error: "", endsInMs: 700, endsAs: "MACRO_RUN_STATE_FAILED",
  }];
  return { macros, runs, states };
}

// The pretended deck of the timer pictures (`?mock=1&mockState=timers`): the states a timer tile has, in two rows of four:
// resting; "Tea" running (3:40 of 5 minutes); "Pizza" up; a running one with a name of 40 characters and an hour's time left;
// up without a name; "Eggs" running short (0:45). Buttons follow. The list is counted from the page's start (main.js sets timersAt).
export function timersMacros() {
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "Everyday", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], wide: 1, high: 1 };
  const timer = (id, label, place) => ({ ...base, id, label, icon: ":timer", color: "#AC93FF", control: "CONTROL_TIMER", place: at(...place) });
  const button = (id, label, icon, color, place) => ({ ...base, id, label, icon: `:${icon}`, color, control: "CONTROL_BUTTON", place: at(...place) });
  const macros = [
    timer("t1", "Set timer", [0, 0]),
    timer("t2", "Tea", [0, 1]),
    timer("t3", "Pizza", [0, 2]),
    timer("t4", "Long name", [0, 3]),
    timer("t5", "Timer", [1, 0]),
    timer("t6", "Eggs", [1, 1]),
    button("web", "Browser", "globe", "#74A6FF", [2, 0]),
    button("files", "Files", "folder", "#FFBE55", [2, 1]),
    button("shot", "Screenshot", "camera", "#FFBE55", [2, 2]),
    button("lock", "Lock PC", "lock-simple", "#74A6FF", [2, 3]),
  ];
  const timers = [
    { macroId: "t2", name: "Tea", state: "TIMER_STATE_RUNNING", lengthMs: 300_000, leftMs: 220_000 },
    { macroId: "t3", name: "Pizza", state: "TIMER_STATE_UP", lengthMs: 600_000, leftMs: 0 },
    { macroId: "t4", name: "Sourdough proofing, the long loaf of the", state: "TIMER_STATE_RUNNING", lengthMs: 7_200_000, leftMs: 3_725_000 },
    { macroId: "t5", name: "", state: "TIMER_STATE_UP", lengthMs: 60_000, leftMs: 0 },
    { macroId: "t6", name: "Eggs", state: "TIMER_STATE_RUNNING", lengthMs: 60_000, leftMs: 45_000 },
  ];
  return { macros: { macros, runs: [], states: [] }, timers: { timers } };
}

// The pretended state of the ringing timer's key (`?mock=1&mockState=ring | ring-two | ring-long | ring-noright`, with a hash for the
// page: #/music, #/touch, #/pc): "Tea" is up and rings (30 seconds from the page's start); `ring-two` has a second one, "Pizza";
// `ring-long` has the PC's name "Living room computer" and the timer "Bread in the oven"; `ring-noright` is a device with no right
// to run buttons, so the key says "Time up" and cannot be pressed.
export function ringState(name = "ring") {
  const base = timersMacros();
  const up = (macroId, label) => ({ macroId, name: label, state: "TIMER_STATE_UP", lengthMs: 300_000, leftMs: 0 });
  // plain-long: the long PC name with no timer ringing, the same page without the key (the baseline of ring-long)
  const timers = name === "plain-long" ? []
    : name === "ring-two" ? [up("t2", "Tea"), up("t3", "Pizza")]
    : name === "ring-long" ? [up("t4", "Bread in the oven")]
    : [up("t2", "Tea")];
  const state = { ...base, timers: { timers }, timersAt: performance.now() };
  if (name === "ring-long" || name === "plain-long") state.hostName = "Living room computer";
  if (name === "ring-noright") state.scopes = ALL_SCOPES.filter((scope) => scope !== "SCOPE_MACROS_RUN");
  return state;
}

// Nothing plays on the PC: the words "Nothing playing", the buttons that cannot be pressed lie flat, the line is grey.
export function quietMedia(now = Date.now()) {
  return {
    ...sampleMedia(now),
    players: [],
    sources: [],
    activePlayerId: "",
    title: "",
    artist: "",
    state: "PLAYBACK_STATE_STOPPED",
    positionMs: 0,
    durationMs: 0,
    artworkId: "",
    canControl: false,
    canSeek: false,
    canNext: false,
    canPrevious: false,
  };
}

// Three things that play: a song, a wide video that is paused and a podcast that is paused. The first is the active one.
function sampleSources(now) {
  const source = (id, name, app, logoId, title, artist, artworkId, positionMs, durationMs, over) => ({
    id, name, app, logoId, title, artist, artworkId, positionMs, durationMs, positionUpdatedAtMs: now,
    state: "PLAYBACK_STATE_PAUSED", canControl: true, canSeek: true, canNext: true, canPrevious: true,
    canShuffle: false, canRepeat: false, shuffle: false, repeat: "REPEAT_MODE_OFF", ...over,
  });
  return [
    source("spotify", "Spotify", "", "logo-spotify", "Night Drive", "Paper Lanterns", "night", 65_000, 214_000,
      { state: "PLAYBACK_STATE_PLAYING", canShuffle: true, canRepeat: true }),
    source("browser", "YouTube", "Firefox", "logo-firefox", "How old bridges are built", "Stone and Steel", "bridge", 412_000, 1_260_000),
    source("podcast", "Podcast", "Chrome", "logo-chrome", "Slow mornings, part 41", "The Kettle", "kettle", 1_210_000, 2_940_000),
  ];
}

export function sampleMedia(now = Date.now()) {
  const sources = sampleSources(now);
  const { id, name, app, logoId, ...active } = sources[0];
  return {
    timestampMs: now,
    available: true,
    unavailableReason: "",
    players: sources.map((source) => ({ id: source.id, name: source.name, state: source.state })),
    sources,
    activePlayerId: id,
    album: "Sample",
    ...active,
    volume: 0.5,
    muted: false,
  };
}

// The pretended covers and program logos (GetMediaArtwork in mock mode): invented pictures, drawn here.
const picture = (w, h, body) => ({
  mime: "image/svg+xml",
  data: new TextEncoder().encode(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${body}</svg>`),
});
const mark = (ground, body) => picture(64, 64, `<circle cx="32" cy="32" r="31" fill="${ground}"/>${body}`);
export const MEDIA_ART = Object.freeze({
  night: picture(600, 600, `<defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2A1454"/><stop offset=".55" stop-color="#A2316E"/><stop offset=".72" stop-color="#FF8A5C"/></linearGradient></defs><rect width="600" height="600" fill="url(#a)"/><circle cx="300" cy="330" r="118" fill="#FFD08A"/><path d="M0 400 120 330 210 392 330 318 450 398 600 326V600H0Z" fill="#3B1450"/><path d="M0 440H600V600H0Z" fill="#1B0B33"/><path d="M286 440h28l120 160H166Z" fill="#2E1450"/><path d="M297 452h6l4 24h-14ZM293 492h14l6 34h-26ZM284 546h32l10 54h-52Z" fill="#FFD08A"/>`),
  bridge: picture(960, 540, `<rect width="960" height="540" fill="#BFE3DC"/><circle cx="760" cy="130" r="62" fill="#FFF3D2"/><path d="M0 330 180 210 330 300 520 170 720 300 960 200V540H0Z" fill="#7FBFB4"/><path d="M0 300H960V350H0Z" fill="#B5583B"/><path d="M0 350H960V540H0Z" fill="#B5583B"/><g fill="#2D7C86"><path d="M50 540V440a95 95 0 0 1 190 0V540ZM290 540V440a95 95 0 0 1 190 0V540ZM530 540V440a95 95 0 0 1 190 0V540ZM770 540V440a95 95 0 0 1 190 0V540Z"/></g><path d="M0 292H960V306H0Z" fill="#8C3E29"/>`),
  kettle: picture(600, 600, `<rect width="600" height="600" fill="#E9B44C"/><circle cx="300" cy="640" r="330" fill="#D98E32"/><path d="M190 250h220a34 34 0 0 1 34 34v96a110 110 0 0 1-110 110h-68a110 110 0 0 1-110-110v-96a34 34 0 0 1 34-34Z" fill="#1F4E46"/><path d="M444 290h26a56 56 0 0 1 0 112h-30v-34h28a22 22 0 0 0 0-44h-24Z" fill="#1F4E46"/><g stroke="#FFF6DF" stroke-width="16" fill="none" stroke-linecap="round"><path d="M240 210c-26-34 26-52 0-90M300 210c-26-34 26-52 0-90M360 210c-26-34 26-52 0-90"/></g>`),
  "logo-spotify": mark("#37C978", `<path d="M18 26q16-6 30 3M20 35q13-4 24 3M22 43q10-2 18 2" stroke="#0B1120" stroke-width="4" fill="none" stroke-linecap="round"/>`),
  "logo-firefox": mark("#FF8A3D", `<circle cx="32" cy="32" r="14" fill="#5B3FA8"/>`),
  "logo-chrome": mark("#F2C230", `<circle cx="32" cy="32" r="13" fill="#3E7BEA" stroke="#fff" stroke-width="4"/>`),
});

/** The whole app state after a successful connection to a PC. */
export function sampleState(now = Date.now()) {
  return {
    connection: "ready",
    error: null,
    hostName: "Studio PC",
    hostId: "mock-host",
    deviceId: "mock-device",
    scopes: [...ALL_SCOPES],
    layout: DEFAULT_LAYOUT,
    usage: sampleUsage(now),
    system: sampleSystem(now),
    network: sampleNetwork(),
    macros: sampleMacros(now),
    media: sampleMedia(now),
    mediaReceivedAtMs: now,
    rttMs: 23,
    usageRefreshLocks: {},
    watchErrors: {},
  };
}

// The pretended alerts (`?mock=1&mockState=alerts`): six, one of them a chat waiting for an answer (the first); `quiet` has
// no waiting one, and two others. Times are counted from the page's start, so they read "now", "4 min", "1 h", "yesterday".
export function alertsList(kind = "six", now = Date.now()) {
  const MIN = 60_000, HOUR = 3_600_000;
  const all = [
    { id: 1, source: "Claude Code", what: "waits", name: "", needsYou: true, sinceMs: now - 20_000 },
    { id: 2, source: "Button", what: "failed", name: "Back up", needsYou: false, sinceMs: now - 4 * MIN },
    { id: 3, source: "OpenCode", what: "done", name: "Tests", needsYou: false, sinceMs: now - 20 * MIN },
    { id: 4, source: "Button", what: "failed", name: "Build: release", needsYou: false, sinceMs: now - HOUR },
    { id: 5, source: "Antigravity", what: "done", name: "", needsYou: false, sinceMs: now - 26 * HOUR },
    { id: 6, source: "Button", what: "failed", name: "Tests", needsYou: false, sinceMs: now - 2 * 24 * HOUR },
  ];
  if (kind === "quiet") return { alerts: [all[2], all[1]] };
  // the sources of the connections: a script's words, GitHub's reviews, a failed build and a mention, and one this phone does not know
  if (kind === "sources") return { alerts: shownAlerts([
    { id: 11, source: "GitHub", what: "waits", name: "website", needsYou: true, sinceMs: now - 3 * MIN },
    { id: 12, source: "Script", what: "says", name: "Backup is done", needsYou: false, sinceMs: now - 6 * MIN },
    { id: 13, source: "GitHub", what: "failed", name: "website", needsYou: false, sinceMs: now - 12 * MIN },
    { id: 14, source: "GitHub", what: "mentioned", name: "website", needsYou: false, sinceMs: now - 40 * MIN },
    { id: 15, source: "GitHub", what: "waits", name: "2 reviews in acme/site", needsYou: true, sinceMs: now - 2 * MIN },
    { id: 16, source: "Mystery", what: "odd", name: "", needsYou: false, sinceMs: now - 50 * MIN },
  ]) };
  return { alerts: all };
}

// The pretended AI chats for the row and the side (`?mock=1&mockState=row-full`): the first one asks, the second works.
export function chatsList(now = Date.now()) {
  const MIN = 60_000;
  return {
    chats: [
      { id: 1, program: "Claude Code", title: "Fix the login page", state: "CHAT_STATE_NEEDS_YOU", sinceMs: now - 3 * MIN },
      { id: 2, program: "OpenCode", title: "Release notes", state: "CHAT_STATE_WORKING", sinceMs: now - 12 * MIN },
    ],
  };
}

// The pretended states of a waiting chat that this device may or may not answer (`?mock=1&mockState=chat-steps | chat-plain |
// chat-answer | chat-off`, docs/mockups/step-35): Claude Code waits, OpenCode works, the alerts are the same as "alerts".
// chat-steps: the device sees the chats but may not answer (the box with the steps, "Pixel 9"); chat-plain: it may answer, no ask
// came; chat-answer: it may answer and an ask waits; chat-off: the device may not see the chats at all.
// The AI programs the PC found, and whether each is on, for the chats-off pictures (`chat-codex-off`: one Claude chat with
// Codex switched off; `chat-all-off`: every program switched off; `chat-no-right`: the device has no right to see the chats).
const CHAT_PROGRAMS_OF = {
  "chat-codex-off": [{ name: "Claude Code", on: true }, { name: "Codex", on: false }],
  "chat-all-off": [{ name: "Claude Code", on: false }, { name: "Codex", on: false }],
  "chat-no-right": [{ name: "Claude Code", on: true }, { name: "Codex", on: true }],
};

export function chatWaitState(name, now = Date.now()) {
  const reads = name !== "chat-off" && name !== "chat-no-right";
  const answers = name === "chat-plain" || name === "chat-answer";
  const scopes = [...ALL_SCOPES, ...(reads ? ["SCOPE_CHATS_READ"] : []), ...(answers ? ["SCOPE_CHATS_ANSWER"] : [])];
  const one = { id: 1, program: "Claude Code", title: "Fix the login page", state: "CHAT_STATE_WORKING", sinceMs: now - 3 * 60_000 };
  return {
    chats: name === "chat-codex-off" ? { chats: [one] } : name === "chat-all-off" ? { chats: [] } : reads ? chatsList(now) : null,
    chatsRight: reads ? "given" : "missing",
    chatPrograms: CHAT_PROGRAMS_OF[name] ?? [],
    alerts: alertsList("six", now),
    chatAsks: name === "chat-answer" ? asksList("ask", now) : null,
    chatAsksAt: name === "chat-answer" ? performance.now() : null,
    scopes,
    pairName: "Pixel 9",
    connection: "ready",
  };
}

// The same state after a reload of the page: this page did not pair, so it has no pairing name ("chat-steps-reload"); the
// sheet then names the device by the store's own name (the mock's "Pixel 9").
export function chatReloadState(now = Date.now()) {
  return { ...chatWaitState("chat-steps", now), pairName: null };
}

// The asks of the AI chats for the pictures (?mockState=ask, ask-long, ask-file, ask-tool, ask-hidden, ask-choice,
// ask-many, ask-own, ask-away): the queue each picture shows. Invented names and words only.
export function asksList(name = "ask", now = Date.now()) {
  const LONG = 'cd ~/work/web-shop && docker run --rm -v "$PWD":/app -w /app node:22 sh -c "npm ci && npm run lint && npm test -- --coverage --reporter=verbose && npm run build -- --mode production && npm run e2e -- --project=chromium --retries=2 && rsync -az --delete dist/ deploy@shop.example.test:/var/www/shop/ && echo deployed"';
  const base = { source: "Claude", title: "Fix the login page", project: "web-shop", sinceMs: now - 40_000, leftMs: 50_000, denyOnly: false };
  const cmd = { ...base, id: "c1", command: { command: "npm test -- --watch=false login", says: "It runs the login tests again to check the fix. Nothing is changed." } };
  const long = { ...base, id: "c2", title: "Ship the new login page", command: { command: LONG, says: "It checks, builds and copies the shop to the test server. About 4 minutes." } };
  const hidden = { ...base, id: "c3", command: { command: "git push origin main\u202E  oc.tset && echo ok", says: "It sends the fix to the shared branch." } };
  const file = {
    ...base, id: "f1",
    file: { file: "src/login/form.js", more: 0, lines: [
      { kind: "FILE_LINE_GONE", text: "const keep = localStorage.getItem('remember');" },
      { kind: "FILE_LINE_GONE", text: "if (keep) form.fill(saved);" },
      { kind: "FILE_LINE_NEW", text: "const keep = sessionStorage.getItem('remember') === 'yes';" },
      { kind: "FILE_LINE_NEW", text: "if (keep === 'yes') form.fill(saved);" },
      { kind: "FILE_LINE_SAME", text: "form.on('submit', send);" },
    ] },
  };
  const tool = { ...base, id: "t1", tool: { tool: "WebFetch", detail: "url: https://shop.example.test/login\nmethod: GET" } };
  const choice = { ...base, id: "q1", questions: { questions: [
    { text: "Which login should the fix change?", header: "Login", several: false, choices: [
      { name: "The email form", explains: "Only the form that sends the code" },
      { name: "Both forms", explains: "The email and the password form" },
      { name: "The password form", explains: "Only the form for a password" }] },
    { text: "Keep the old session cookie?", header: "Session", several: false, choices: [
      { name: "Yes", explains: "Users stay signed in after a reload" },
      { name: "No", explains: "Clear it when they log out" }] },
  ] } };
  const many = { ...base, id: "m1", source: "Claude", title: "Update the tests", questions: { questions: [
    { text: "Which checks should run before the build?", header: "Checks", several: true, choices: [
      { name: "Lint", explains: "Style and simple mistakes" },
      { name: "Unit tests", explains: "Fast, about 1 minute" },
      { name: "End-to-end tests", explains: "Full run in a browser, about 6 minutes" }] },
  ] } };
  const own = { ...base, id: "o1", title: "Add dark mode", questions: { questions: [
    { text: "Which color for the button?", header: "Color", several: false, choices: [
      { name: "Blue", explains: "The color of the other buttons" },
      { name: "Green", explains: "Matches the Done lamp" }] },
  ] } };
  const whole = { ...base, id: "f2", file: { ...file.file, note: "Writes the whole file." } };
  const oc = { ...base, source: "OpenCode", title: "Refactor the parser", project: "web-shop", leftMs: 0 };
  const opencode = { ...oc, id: "oc1", command: { command: "npm run build", says: "It builds the shop once more." } };
  const opencodeQuestion = { ...oc, id: "oq1", choicesOnly: true, questions: { questions: [
    { text: "Which parser should the refactor use?", header: "Parser", several: false, choices: [
      { name: "The new one", explains: "Faster, same output" },
      { name: "The old one", explains: "Keeps every edge case" }] },
  ] } };
  const sets = {
    "ask-file-whole": [whole],
    ask: [cmd, file, choice],
    "ask-long": [long],
    "ask-file": [file],
    "ask-tool": [tool],
    "ask-hidden": [hidden],
    "ask-choice": [choice],
    "ask-many": [many],
    "ask-own": [own],
    "ask-away": [cmd],
    "ask-cmd": [cmd],
    // OpenCode's asks: no time of their own (leftMs 0 and nothing counts down), a question with choices only, and an answer that
    // the PC does not take the first time (ASK_FAILED, mockFail: the mock store clears it after that)
    "ask-opencode": [opencode],
    "ask-opencode-question": [opencodeQuestion],
    "ask-opencode-failed": [{ ...opencode, id: "of1", mockFail: true }],
    "ask-opencode-sending": [{ ...opencode, id: "os1", mockSlowMs: 60_000 }],
    "ask-opencode-lost": [{ ...opencode, id: "ol1", mockLost: true }],
  };
  // a question with n choices, one or several, of Claude or OpenCode: "ask-q-<claude|opencode>-<n>-<one|several>" (for the layout of
  // the sheet on a phone on its side); "-sending" waits for the PC a long time, "-lost" loses the link when it is answered
  const QUESTION = /^ask-q-(claude|opencode)-(\d)-(one|several)(-sending|-lost)?$/.exec(name);
  if (QUESTION) {
    const [, prog, count, mode, slow] = QUESTION;
    const names = ["Lint", "Unit tests", "End-to-end tests", "Type check"];
    const explains = ["Style and simple mistakes", "Fast, about 1 minute", "Full run in a browser, about 6 minutes", "Checks the types of the whole project"];
    const choices = Array.from({ length: Number(count) }, (_, i) => ({ name: names[i], explains: explains[i] }));
    const source = prog === "claude" ? "Claude" : "OpenCode";
    const ask = { ...base, source, id: `q-${prog}-${count}-${mode}`, title: "Update the tests", leftMs: prog === "claude" ? 50_000 : 0, questions: { questions: [
      { text: "Which checks should run before the build?", header: "Checks", several: mode === "several", choices } ] } };
    if (source === "OpenCode") ask.choicesOnly = true;
    if (slow === "-sending") ask.mockSlowMs = 60_000;
    if (slow === "-lost") ask.mockLost = true;
    return { asks: [ask] };
  }
  const asks = (sets[name] ?? sets.ask).map((ask) => ({ ...ask }));
  return { asks };
}

// The pretended deck of the talk pictures (`?mock=1&mockState=talk`, docs/mockups/step-26 "talk-rest"): the Work deck with a
// Hold to talk tile (2 by 1) among its buttons. `talk-kept`: the PC says the mic is open. `talk-lost`: the PC closed it
// because the connection ended. `talk` alone: the mic is shut. `talk-small`, `talk-small-kept`, `talk-small-lost`: the same
// with the talk tile 1 by 1 (the small tiles, docs/design.md "Tiles").
// `talk-mute...` is the tile that mutes while held (the talk-window paper, step 7a), with the same deck: at rest the mic is open
// ("Hold to mute"); `-off`: the PC says the mic is muted ("Muted on the PC"); `-lost`: the connection ended with the mic open
// ("Mic open, no connection"); `-kept`: the mic is open at rest, and the picture slides the finger up and lets go (an EVAL step
// in web-shots), so the PC says muted and the tile reads "Muted. Tap to open".
export function talkMacros(preset = "talk") {
  // `talk-both...`: the opening tile and the muting tile side by side, both 1 by 1, to compare them (`-kept`, `-lost`, `-off`).
  const both = preset.startsWith("talk-both");
  const mutes = !both && preset.startsWith("talk-mute");   // the muting tile alone, always 1 by 1 (a talk tile is)
  const small = both || mutes || preset.startsWith("talk-small");
  const kept = preset === "talk-kept" || preset === "talk-small-kept";
  const lost = preset.endsWith("-lost");
  const off = preset.endsWith("-off");
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "Work", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [] };
  const button = (id, label, icon, color, place, wide = 1, high = 1, extra = {}) => ({ ...base, id, label, icon: `:${icon}`, color, control: "CONTROL_BUTTON", place: at(...place), wide, high, ...extra });
  const talk = (id, place, muting) => (muting
    ? button(id, "Hold to mute", "microphone", "#4FD69A", place, small ? 1 : 2, 1, { control: "CONTROL_TALK", holdsKeys: true, heldMutes: true })
    : button(id, "Hold to talk", "microphone-slash", "#D5DDEE", place, small ? 1 : 2, 1, { control: "CONTROL_TALK", holdsKeys: true }));
  const macros = [
    button("shot", "Screenshot", "camera", "#FFBE55", [0, 0]),
    button("web", "Browser", "globe", "#74A6FF", [0, 1]),
    button("files", "Files", "folder", "#FFBE55", [0, 2]),
    talk("talk", [1, 0], mutes),
    ...(both ? [talk("talk2", [1, 1], true)] : []),
    button("yt", "YouTube", "youtube-logo", "#FF7A66", [1, 2]),
    button("mail", "Mail", "envelope-simple", "#74A6FF", [2, 0]),
    button("notes", "Notes", "note-pencil", "#52CDEB", [2, 1]),
  ];
  // The PC's words: the opening mic is shut at rest (open only when a hold keeps it, in the kept preset); the muting mic is
  // open at rest, and shut with `-off`. A PC that lost the connection with a mic open says so (`-lost`).
  const openingOpen = both ? false : mutes ? !off : kept;
  const states = [{ macroId: "talk", state: openingOpen ? "SWITCH_STATE_ON" : "SWITCH_STATE_OFF", sinceMs: 0, closedAtMs: 0, opening: false, closedByLink: lost }];
  if (both) states.push({ macroId: "talk2", state: off ? "SWITCH_STATE_OFF" : "SWITCH_STATE_ON", sinceMs: 0, closedAtMs: 0, opening: false, closedByLink: lost });
  return { macros, runs: [], states };
}

// The pretended deck of the mic pictures (`?mock=1&mockState=mic-hears | mic-quiet | mic-off | mic-old`, docs/mockups/step-25): a
// Mic button 1 by 1 and one 2 by 1, both the PC's mic. `mic-hears`: the mic is on and hears a voice; `mic-quiet`: on, and the
// voice is silent (No sound after 5 s); `mic-off`: muted. `mic-old`: the same deck from a PC that sends no level, so the Mic
// buttons are today's (no slot).
export function micMacros(preset = "mic-hears") {
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "Work", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [] };
  const button = (id, label, icon, color, place, wide = 1, high = 1, extra = {}) => ({ ...base, id, label, icon: `:${icon}`, color, control: "CONTROL_BUTTON", place: at(...place), wide, high, ...extra });
  const mic = (id, place, wide) => button(id, "Mic", "microphone", "#4FD69A", place, wide, 1, {
    isSwitch: true, onWord: "On", offWord: "Muted", warnWhenOff: true, showsMicLevel: preset !== "mic-old",
  });
  const macros = [
    mic("mic", [0, 0], 1),
    mic("mic2", [0, 1], 2),
    button("web", "Browser", "globe", "#74A6FF", [0, 3]),
    button("files", "Files", "folder", "#FFBE55", [1, 0]),
    button("yt", "YouTube", "youtube-logo", "#FF7A66", [1, 1]),
    button("notes", "Notes", "note-pencil", "#52CDEB", [1, 2]),
  ];
  const state = preset === "mic-off" ? "SWITCH_STATE_OFF" : "SWITCH_STATE_ON";
  const states = ["mic", "mic2"].map((macroId) => ({ macroId, state, sinceMs: 0, closedAtMs: 0, opening: false }));
  return { macros, runs: [], states };
}

// The pretended deck of the info pictures (`?mock=1&mockState=new-tiles`, docs/mockups/step-26 "tiles"): the Work deck of eight info
// tiles, small and wide, with each state once: normal, needs a look (amber, red lamp), a meter, out of date ("From 14:02"), no
// answer, a time in another city, and one with no value yet. The readings are counted from the moment the page starts.
export function newTilesMacros(now = Date.now()) {
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "Work", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], control: "CONTROL_INFO" };
  const info = (id, label, place, wide, extra = {}) => ({ ...base, id, label, icon: ":timer", color: "#52CDEB", place: at(...place), wide, high: 1, infoOf: extra.infoOf ?? "script" });
  const plain = (id, label, icon, color, place) => ({ ...base, id, label, icon: `:${icon}`, color, control: "CONTROL_BUTTON", place: at(...place), wide: 1, high: 1 });
  const macros = [
    plain("shot", "Screenshot", "camera", "#FFBE55", [0, 0]),
    info("disk", "Disk", [0, 1], 1),
    info("build", "Build", [0, 2], 2),
    info("meeting", "Next meeting", [1, 0], 1),
    info("reviews", "Reviews", [1, 1], 1),
    info("launch", "Launch", [1, 2], 1),
    info("days", "Days to launch", [1, 3], 1),
    info("limit", "Claude limit", [2, 0], 2),
    info("tokyo", "Time in Tokyo", [2, 2], 1),
    info("lima", "Time in Lima", [3, 0], 2),
    plain("mail", "Mail", "envelope-simple", "#74A6FF", [3, 2]),
  ];
  const reading = (value, line, extra = {}) => ({ value, line, kind: "INFO_KIND_OK", atMs: now, ...extra });
  const states = [
    { macroId: "disk", state: "SWITCH_STATE_UNKNOWN", info: reading("94%", "Almost full", { warn: true }) },
    { macroId: "meeting", state: "SWITCH_STATE_UNKNOWN", info: reading("14:30", "Team call") },
    { macroId: "build", state: "SWITCH_STATE_UNKNOWN", info: reading("Failed", "release, 4 min ago", { warn: true, atMs: now - 4 * 60_000 }) },
    { macroId: "reviews", state: "SWITCH_STATE_UNKNOWN", info: reading("2", "to review") },
    { macroId: "limit", state: "SWITCH_STATE_UNKNOWN", info: reading("43% used", "Resets in 1 h 48 min", { meter: 0.43 }) },
    { macroId: "launch", state: "SWITCH_STATE_UNKNOWN", info: reading("12 days", "From 14:02", { kind: "INFO_KIND_OLD", atMs: now - 90 * 60_000 }) },
    { macroId: "tokyo", state: "SWITCH_STATE_UNKNOWN", info: { value: "", line: "", zone: "Asia/Tokyo", kind: "INFO_KIND_OK", atMs: now } },
    { macroId: "lima", state: "SWITCH_STATE_UNKNOWN", info: { value: "No answer", line: "Last try 14:05", kind: "INFO_KIND_NO_ANSWER", atMs: now } },
  ];
  return { macros, runs: [], states };
}

// The pretended deck of the connections' tiles (`?mock=1&mockState=conn-deck | conn-waits | conn-away | conn-refused | conn-states`,
// docs/mockups/step-36): the GitHub deck with its tiles (pull requests with rows, reviews, issues, a release and a workflow with
// rows, and the buttons below), the release that waits with its alert (conn-waits), the PC away (conn-away), a PC that refuses
// OpenInfo (conn-refused), and every tile in every state in four columns (conn-states). The readings are the PC's words; the
// numbers are made up. The rows are what a tap opens.
const CONN_PRS = [
  { title: "river/drawer-shop #41", line: "Checks pass", tone: "INFO_TONE_GOOD" },
  { title: "river/web-shop #12", line: "1 check failed", tone: "INFO_TONE_FAILED" },
  { title: "river/notes #7", line: "Checks running", tone: "INFO_TONE_RUNNING" },
];
const CONN_STEPS = [
  { title: "Check", line: "Passed", tone: "INFO_TONE_GOOD" },
  { title: "Linux files", line: "Done", tone: "INFO_TONE_GOOD" },
  { title: "Windows files", line: "Done", tone: "INFO_TONE_GOOD" },
  { title: "Sign", line: "Waits for your approval", tone: "INFO_TONE_WAITS" },
  { title: "Publish", line: "Not yet", tone: "INFO_TONE_LATER" },
];
const CONN_RUNS = [
  { title: "#418 Add the release steps", line: "Passed, 12 min ago", tone: "INFO_TONE_GOOD" },
  { title: "#417 Fix the tile sizes", line: "Failed: Rust tests, 1 h ago", tone: "INFO_TONE_FAILED" },
  { title: "#416 Update the notes page", line: "Passed, Yesterday", tone: "INFO_TONE_GOOD" },
  { title: "#415 Tidy the help pages", line: "Passed, Yesterday", tone: "INFO_TONE_GOOD" },
  { title: "#414 Bump the packages", line: "Failed: Linux tests, 2 days ago", tone: "INFO_TONE_FAILED" },
];

export function connMacros(now = Date.now()) {
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "GitHub", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], control: "CONTROL_INFO", icon: "", color: "#52CDEB", high: 1, wide: 1 };
  const tile = (id, label, infoOf, place, wide = 1) => ({ ...base, id, label, infoOf, place: at(...place), wide });
  const plain = (id, label, icon, color, place) => ({ ...base, id, label, icon: `:${icon}`, color, control: "CONTROL_BUTTON", infoOf: "", place: at(...place), wide: 1 });
  const macros = [
    tile("pr", "Pull requests", "pulls", [0, 0]),
    tile("rev", "Reviews wait for you", "reviews", [0, 1]),
    tile("iss", "Issues and mentions", "inbox", [0, 2]),
    plain("gh-open", "Open a project", "folder-open", "#74A6FF", [0, 3]),
    tile("rel", "drawer-shop", "release", [1, 0], 2),
    tile("wf", "CI", "workflow", [1, 2], 2),
    plain("lock", "Lock PC", "lock-simple", "#D5DDEE", [2, 0]),
    plain("mail", "Mail", "envelope-simple", "#74A6FF", [2, 1]),
    plain("shot", "Capture", "camera", "#D5DDEE", [2, 2]),
    plain("web", "Browser", "globe", "#74A6FF", [2, 3]),
  ];
  const reading = (value, line, extra = {}) => ({ value, line, kind: "INFO_KIND_OK", atMs: now, ...extra });
  const info = {
    pr: reading("3", "1 failed", { tone: "INFO_TONE_FAILED", rows: CONN_PRS, rowsTitle: "Pull requests" }),
    rev: reading("2", "", { tone: "INFO_TONE_WAITS" }),
    iss: reading("2 new", ""),
    rel: reading("0.3.0", "Building, 2 of 5", { tone: "INFO_TONE_RUNNING", meter: 0.4, rows: CONN_STEPS, rowsTitle: "drawer-shop 0.3.0", rowsHint: "Approve it on GitHub.", opens: true }),
    wf: reading("Running, 4 min", "", { tone: "INFO_TONE_RUNNING", rows: CONN_RUNS, rowsTitle: "CI", rowsHint: "The last five runs" }),
  };
  const states = Object.entries(info).map(([macroId, value]) => ({ macroId, state: "SWITCH_STATE_UNKNOWN", info: value }));
  return { macros, runs: [], states };
}

// the connection tile of the waiting release: amber, and its alert over the row
export function connWaitsMacros(now = Date.now()) {
  const data = connMacros(now);
  const states = data.states.map((st) => (st.macroId === "rel"
    ? { ...st, info: { ...st.info, value: "0.3.0", line: "Waits for your approval", tone: "INFO_TONE_WAITS", meter: undefined } }
    : st));
  return { ...data, states };
}

// every tile in every state (conn-states): the four columns, in the order of the drawing (docs/mockups/step-36, the states picture)
export function connStatesMacros(now = Date.now()) {
  const base = { description: "", group: "States", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], control: "CONTROL_INFO", icon: "", color: "#52CDEB", high: 1 };
  const cells = [
    ["s-pr", "Pull requests", "pulls", 1, { value: "3", line: "1 failed", tone: "INFO_TONE_FAILED", rows: CONN_PRS, rowsTitle: "Pull requests", opens: true }],
    ["s-pr-wide", "Pull requests", "pulls", 2, { value: "3 open", line: "2 passed, 1 failed", tone: "INFO_TONE_FAILED", rows: CONN_PRS, rowsTitle: "Pull requests", opens: true }],
    ["s-pr-old", "Pull requests", "pulls", 1, { value: "3", line: "From 14:02", kind: "INFO_KIND_OLD" }],
    ["s-pr-none", "Pull requests", "pulls", 2, { value: "None open", line: "" }],
    ["s-pr-off", "Pull requests", "pulls", 2, { value: "", line: "Off on this device", kind: "INFO_KIND_OLD" }],
    ["s-pr-sign", "Pull requests", "pulls", 2, { value: "", line: "Sign in on the PC", kind: "INFO_KIND_NO_ANSWER" }],
    ["s-rev", "Reviews wait for you", "reviews", 1, { value: "2", line: "", tone: "INFO_TONE_WAITS" }],
    ["s-iss", "Issues and mentions", "inbox", 1, { value: "2 new", line: "" }],
    ["s-iss-none", "Issues and mentions", "inbox", 2, { value: "Nothing new", line: "" }],
    ["s-rel", "drawer-shop", "release", 2, { value: "0.3.0", line: "Building, 2 of 5", tone: "INFO_TONE_RUNNING", meter: 0.4, rows: CONN_STEPS, rowsTitle: "drawer-shop 0.3.0", opens: true }],
    ["s-rel-wait", "drawer-shop", "release", 2, { value: "0.3.0", line: "Waits for your approval", tone: "INFO_TONE_WAITS", rows: CONN_STEPS, rowsTitle: "drawer-shop 0.3.0", opens: true }],
    ["s-rel-pub", "drawer-shop", "release", 2, { value: "0.3.0", line: "Public, 5 min ago", tone: "INFO_TONE_GOOD", atMs: now - 5 * 60_000, rows: CONN_STEPS, rowsTitle: "drawer-shop 0.3.0", opens: true }],
    ["s-rel-fail", "drawer-shop", "release", 2, { value: "0.3.0", line: "Failed: sign", tone: "INFO_TONE_FAILED", rows: CONN_STEPS, rowsTitle: "drawer-shop 0.3.0", opens: true }],
    ["s-rel-none", "drawer-shop", "release", 2, { value: "No release yet", line: "" }],
    ["s-wf", "CI", "workflow", 2, { value: "Running, 4 min", line: "", tone: "INFO_TONE_RUNNING", rows: CONN_RUNS, rowsTitle: "CI", rowsHint: "The last five runs", opens: true }],
    ["s-wf-pass", "CI", "workflow", 2, { value: "Passed, 12 min ago", line: "", tone: "INFO_TONE_GOOD", atMs: now - 12 * 60_000, rows: CONN_RUNS, rowsTitle: "CI", opens: true }],
    ["s-wf-fail", "CI", "workflow", 2, { value: "Failed: Rust tests", line: "", tone: "INFO_TONE_FAILED", rows: CONN_RUNS, rowsTitle: "CI", opens: true }],
    ["s-meet", "Next meeting", "meeting", 1, { value: "14:30", line: "Team call" }],
    ["s-two-waits", "Your chats work", "chats", 1, { value: "2 waits", line: "" }],
    ["s-today", "Today", "today", 1, { value: "3", line: "left" }],
    ["s-chats", "Your chats work", "chats", 1, { value: "2", line: "1 waits", tone: "INFO_TONE_WAITS" }],
    ["s-newest", "Newest chat", "newest_chat", 2, { value: "Fix the login page", line: "Waiting for your answer", tone: "INFO_TONE_WAITS" }],
    ["s-long", "Pull requests of every project in the shared team workspace", "pulls", 1, { value: "12", line: "Waiting for a long, long review by the whole team", tone: "INFO_TONE_WAITS", rows: CONN_PRS, rowsTitle: "Pull requests", rowsHint: "" }],
  ];
  // one after another in four columns; a wide one takes two, and starts the next row when it does not fit
  let row = 0, col = 0;
  const macros = cells.map(([id, label, infoOf, wide]) => {
    if (col + wide > 4) { row += 1; col = 0; }
    const place = { row, column: col };
    col += wide;
    if (col >= 4) { row += 1; col = 0; }
    return { ...base, id, label, infoOf, place, wide };
  });
  const states = cells.map(([macroId, , , , value]) => ({ macroId, state: "SWITCH_STATE_UNKNOWN", info: { kind: "INFO_KIND_OK", atMs: now, ...value } }));
  return { macros, runs: [], states };
}

// The pretended state for `?mock=1&mockState=conn-…` (see main.js): the deck, and the alert or the PC away where the picture needs
// them. Unknown names give the GitHub deck.
export function connState(name, now = Date.now()) {
  if (name === "conn-states") return { macros: connStatesMacros(now) };
  // the host sends the approval with the project's name: "drawer-shop 0.3.0 waits for your approval", which the tap matches to the tile
  if (name === "conn-waits") return { macros: connWaitsMacros(now), alerts: { alerts: [{ id: 31, source: "GitHub", what: "approval", name: "drawer-shop 0.3.0", needsYou: true, sinceMs: now - 2 * 60_000 }] } };
  // ten rows on one tile: the sheet scrolls between its title and its key
  if (name === "conn-ten") {
    const ten = Array.from({ length: 10 }, (_, i) => ({ title: `river/project-${i + 1} #${100 + i}`, line: i % 3 === 1 ? "1 check failed" : "Checks pass", tone: i % 3 === 1 ? "INFO_TONE_FAILED" : "INFO_TONE_GOOD" }));
    const data = connMacros(now);
    return { macros: { ...data, states: data.states.map((st) => (st.macroId === "pr" ? { ...st, info: { ...st.info, rows: ten, rowsTitle: "Pull requests", opens: true } } : st)) } };
  }
  if (name === "conn-away") return { macros: connMacros(now), connection: "offline" };
  return { macros: connMacros(now) };
}

// The pretended deck of the steps pictures (`?mock=1&mockState=steps-run | steps-fail | steps-notready`, docs/mockups/step-26): "Start
// stream" (2 by 1) runs four steps, and the PC sends their names with the button (stepNames; the others have none); the mock store runs them (core/mock-store.js, options.steps). It has no run at the start: a
// tap starts it, as on the PC.
export const STREAM_STEPS = ["Open OBS", "Wait 3 seconds", "Press Ctrl F9", "Run a script"];
// twelve steps (the most a button has), one of them with a long name: `steps-many`, `steps-many-fail`, `steps-many-notready`
export const MANY_STEPS = ["Open OBS", "Wait 3 seconds", "Press Ctrl F9", "Open the browser at the stream settings page for the evening show", "Wait 2 seconds", "Press Ctrl Shift M", "Run a script", "Set the volume to 40 percent", "Open the chat window", "Wait 5 seconds", "Press F5", "Check the stream"];
export function stepsMacros(names = STREAM_STEPS) {
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "Work", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], control: "CONTROL_BUTTON", high: 1 };
  const button = (id, label, icon, color, place, wide = 1) => ({ ...base, id, label, icon: `:${icon}`, color, place: at(...place), wide, stepNames: [] });
  const macros = [
    { ...button("stream", "Start stream", "broadcast", "#74A6FF", [0, 0], 2), stepNames: names },   // the PC sends the names with the button
    button("files", "Files", "folder", "#FFBE55", [0, 2]),
    button("web", "Browser", "globe", "#74A6FF", [0, 3]),
    button("shot", "Screenshot", "camera", "#FFBE55", [1, 0]),
    button("mail", "Mail", "envelope-simple", "#74A6FF", [1, 1]),
    button("notes", "Notes", "note-pencil", "#52CDEB", [1, 2]),
    button("yt", "YouTube", "youtube-logo", "#FF7A66", [1, 3]),
  ];
  return { macros, runs: [], states: [] };
}

// ---- the network, the speed test and On air (`?mock=1&mockState=net-off|speed-done|air|...`)

const MBIT = 125_000;   // bytes per second in one Mbit/s

/** The PC's system news with the rates in Mbit/s (`down`, `up`). */
export function networkSystem({ down = 40, up = 4 } = {}, now = Date.now()) {
  return { ...sampleSystem(now), netRxBytesPerSec: down * MBIT, netTxBytesPerSec: up * MBIT };
}

/** The PC's NetworkReading (STREAM_NETWORK): Wi-Fi and an answer in 12 ms by default; `state` is NETWORK_STATE_*. */
export function networkReading({ state = "NETWORK_STATE_WORKS", answerMs = 12, offlineSince = 0, link = "LINK_KIND_WIFI" } = {}) {
  return { link, state, answerMs: state === "NETWORK_STATE_OFFLINE" ? undefined : answerMs, offlineSinceMs: offlineSince };
}

export const sampleNetwork = () => networkReading();

// The Internet info tiles in three states, 1 by 1 and 2 by 1 (`?mock=1&mockState=internet`): Works, Slow, No internet.
export function internetMacros(now = Date.now()) {
  const proto = connMacros(now).macros[0];
  const at = (row, column) => ({ row, column });
  const tile = (id, place, wide) => ({ ...proto, id, label: "Internet", infoOf: "internet", control: "CONTROL_INFO", place: at(...place), wide });
  const macros = [
    tile("net-ok", [0, 0], 1), tile("net-slow", [0, 1], 1), tile("net-off", [0, 2], 1),
    tile("net-ok-wide", [1, 0], 2), tile("net-slow-wide", [1, 2], 2), tile("net-off-wide", [2, 0], 2),
  ];
  const reading = (value, line, tone) => ({ value, line, kind: "INFO_KIND_OK", atMs: now, tone });
  const info = {
    "net-ok": reading("Works", "12 ms", "INFO_TONE_GOOD"),
    "net-slow": reading("Slow", "240 ms", "INFO_TONE_WAITS"),
    "net-off": reading("No internet", "Since 14:02", "INFO_TONE_FAILED"),
    "net-ok-wide": reading("Works", "12 ms", "INFO_TONE_GOOD"),
    "net-slow-wide": reading("Slow", "240 ms", "INFO_TONE_WAITS"),
    "net-off-wide": reading("No internet", "Since 14:02", "INFO_TONE_FAILED"),
  };
  const states = Object.entries(info).map(([macroId, value]) => ({ macroId, state: "SWITCH_STATE_UNKNOWN", info: value }));
  return { macros, runs: [], states };
}

// The last three tests, newest first, as the PC keeps them (times are pretended from `now`).
export function speedLast(now = Date.now()) {
  const H = 3_600_000;
  return [
    { atMs: now - H, downMbit: 405, upMbit: 37, answerMs: 12 },
    { atMs: now - 24 * H, downMbit: 388, upMbit: 35, answerMs: 14 },
    { atMs: now - 5 * 24 * H, downMbit: 412, upMbit: 38, answerMs: 11 },
  ];
}

/** The sentence the PC gives a result (the same rules as the PC's words, speed/words.rs). */
export function speedWords(down, up) {
  if (up < 3) return "Video calls may stutter: sending is slow.";
  if (down < 5) return "Enough for mail and web pages.";
  if (down < 25) return "Good for video in HD.";
  if (down < 100) return "Good for video calls and 4K films.";
  return "Fast enough for everything at once.";
}

/** A speed test that is not running: the last three results, nothing shown yet. */
export function speedIdle(now = Date.now()) {
  return { phase: "SPEED_PHASE_IDLE", downMbit: 0, upMbit: 0, answerMs: 0, progress: 0, words: "", last: speedLast(now), metered: false };
}

/** A finished test, 412 down and 38 up, with the last three. */
export function speedDone(now = Date.now()) {
  return { phase: "SPEED_PHASE_DONE", downMbit: 412, upMbit: 38, answerMs: 12, progress: 1, words: speedWords(412, 38), last: speedLast(now), metered: false };
}

/** What is on air: "none", "mic" (Discord, since 14:02), "camera" (Chrome), "both", or "muted" (the mic is muted). */
export function onAirSample(kind = "none", now = Date.now()) {
  const MIN = 60_000;
  const mic = kind === "mic" || kind === "both" || kind === "muted" ? [{ program: "Discord", sinceMs: now - 64 * MIN }] : [];
  const camera = kind === "camera" || kind === "both" ? [{ program: "Chrome", sinceMs: now - 4 * MIN }] : [];
  return { mic, camera, micMuted: kind === "muted" };
}

// A deck that follows a program (step 28): an Everyday deck and a Stream deck that OBS Studio brings to the front, with two
// buttons not allowed yet. `not-allowed` opens the Stream deck; `follow` opens the Everyday one, and the page moves the front.
export function followMacros() {
  const at = (row, column) => ({ row, column });
  const button = (id, label, icon, color, place, group, extra = {}) => ({
    id, label, description: "", group, icon: `:${icon}`, color, confirm: false, iconHash: "", isSwitch: false,
    onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, control: "CONTROL_BUTTON",
    blind: false, choices: [], place: at(...place), wide: 1, high: 1, notAllowed: false, ...extra,
  });
  const everyday = "Everyday", stream = "Stream";
  const macros = [
    button("web", "Browser", "globe", "#74A6FF", [0, 0], everyday),
    button("files", "Files", "folder", "#FFBE55", [0, 1], everyday),
    button("shot", "Screenshot", "camera", "#FFBE55", [0, 2], everyday),
    button("lock", "Lock PC", "lock-simple", "#74A6FF", [0, 3], everyday),
    button("mic", "Mic", "microphone", "#4FD69A", [1, 0], everyday, { isSwitch: true, onWord: "On", offWord: "Off" }),
    button("talk", "Talk", "chat-circle-dots", "#74A6FF", [1, 1], everyday),
    button("obs", "OBS", "broadcast", "#FF7A66", [0, 0], stream, { notAllowed: true }),
    button("chat", "Chat", "chats", "#AC93FF", [0, 1], stream, { notAllowed: true }),
    button("mute", "Mute mic", "microphone", "#4FD69A", [0, 2], stream, { isSwitch: true, onWord: "On", offWord: "Off" }),
    button("record", "Record", "record", "#FF7A66", [0, 3], stream),
    button("camera", "Camera", "video-camera", "#52CDEB", [1, 0], stream),
    button("lockb", "Lock", "lock-simple", "#74A6FF", [1, 1], stream),
  ];
  return {
    macros, runs: [], states: [],
    deckPrograms: [{ deck: stream, program: "OBS Studio" }],
  };
}

// One button of each kind, every one not allowed yet (deck/deck.js dims each and says so): a talk tile, an info tile, a
// connection tile, a wheel, a slider, one of a few, a music tile, an AI limits tile, a switch, a steps button and a key.
export function kindsMacros() {
  const pick = (list, id) => list.macros.find((m) => m.id === id);
  const sources = [
    [talkMacros("talk"), "talk", [0, 0], 2],
    [newTilesMacros(), "disk", [0, 2], 2],
    [connMacros(), "pr", [1, 0], 2],
    [tilesMacros(), "vol", [1, 2], 2],
    [tilesMacros(), "bright", [2, 0], 4],
    [tilesMacros(), "output", [3, 0], 2],
    [tilesMacros(), "now", [3, 2], 2],
    [tilesMacros(), "limits", [4, 0], 2],
    [tilesMacros(), "dnd", [4, 2], 1],
    [stepsMacros(), "stream", [4, 3], 1],
    [tilesMacros(), "web", [5, 0], 1],
  ];
  const macros = sources.map(([list, id, place, wide]) => ({ ...pick(list, id), group: "Kinds", place: { row: place[0], column: place[1] }, wide, high: 1, notAllowed: true }));
  return { macros, runs: [], states: [] };
}

// The pretended deck of the step 42 pictures (`?mock=1&mockState=step42-deck | step42-muted | step42-failed | step42-why |
// step42-air | step42-air-sheet`, docs/mockups/step-42): the Everyday deck with the mic, the sound and the Discord keys that
// follow the real state, and eight programs. "Start Claude" fails with a missing file when it is pressed. A PC that cannot see
// the mic and camera (`step42-air`) says so on the line under its name; `step42-unknown` has a mic the PC cannot tell about.
// The chats of four AI programs, for the step 42 logo picture (`step42-logos-chats`): one of each state a chat shows.
function step42Chats(now) {
  const MIN_MS = 60_000;
  return { chats: [
    { id: 1, program: "Claude Code", title: "Fix the login page", state: "CHAT_STATE_NEEDS_YOU", sinceMs: now - 3 * MIN_MS },
    { id: 2, program: "Codex", title: "Add the export button", state: "CHAT_STATE_WORKING", sinceMs: now - 12 * MIN_MS },
    { id: 3, program: "OpenCode", title: "Release notes", state: "CHAT_STATE_DONE", sinceMs: now - 40 * MIN_MS },
    { id: 4, program: "Antigravity", title: "Check the build", state: "CHAT_STATE_WORKING", sinceMs: now - 5 * MIN_MS },
    { id: 5, program: "Claude Code", title: "Update the readme", state: "CHAT_STATE_FAILED", sinceMs: now - 7 * MIN_MS },
    { id: 6, program: "Codex", title: "Fix the lint", state: "CHAT_STATE_STOPPED", sinceMs: now - 9 * MIN_MS },
  ] };
}
export function step42State(name = "step42-deck", now = Date.now()) {
  const at = (row, column) => ({ row, column });
  const base = { description: "", group: "Everyday", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [] };
  const button = (id, label, icon, color, place, extra = {}) => ({ ...base, id, label, icon: `:${icon}`, color, control: "CONTROL_BUTTON", place: at(...place), wide: 1, high: 1, ...extra });
  const sw = (id, label, icon, place, onWord, offWord) => button(id, label, icon, "#4FD69A", place, { isSwitch: true, onWord, offWord, warnWhenOff: true });
  const macros = [
    sw("mic", "Mic", "microphone", [0, 0], "On", "Muted"),
    sw("snd", "Sound", "speaker-high", [0, 1], "On", "Muted"),
    sw("dm", "Discord mic", "microphone", [0, 2], "Mic on", "Muted"),
    sw("dd", "Discord sound", "headphones", [0, 3], "Sound on", "Deafened"),
    button("p1", "Firefox", "globe", "#FF7A66", [1, 0]),
    button("p2", "Discord", "chat-circle-dots", "#74A6FF", [1, 1]),
    button("p3", "Spotify", "music-notes", "#4FD69A", [1, 2]),
    button("p4", "Files", "folder", "#FFBE55", [1, 3]),
    button("p5", "Code", "code", "#52CDEB", [2, 0]),
    button("p6", "Steam", "game-controller", "#74A6FF", [2, 1]),
    button("p7", "Mail", "envelope-simple", "#FF7A66", [2, 2]),
    button("p8", "Music", "music-notes", "#FFBE55", [2, 3]),
    button("cl", "Start Claude", "terminal-window", "#A78BFA", [3, 0], { mockFault: "RUN_FAULT_FILE_GONE" }),
    button("shot", "Capture", "camera", "#A3B0CB", [3, 2]),
    button("lock", "Lock", "lock-simple", "#A3B0CB", [3, 3]),
  ];
  // step42-logos: the program keys have an icon hash and no icon of their own, so the PC's picture is asked for (Mail has a hash
  // and no picture: its stand-in shows). step42-logos-chats: the same deck, and the AI chats of four programs.
  const logos = name.startsWith("step42-logos");
  const shown = logos ? macros.map((m) => (/^p[1-7]$/.test(m.id) ? { ...m, icon: "", iconHash: `h-${m.id}`, ...(m.id === "p2" ? { mockFault: "RUN_FAULT_FILE_GONE" } : {}) } : m)) : macros;
  const off = name === "step42-muted";
  const sws = ["mic", "snd", "dm", "dd"].map((macroId) => ({ macroId, state: off ? "SWITCH_STATE_OFF" : "SWITCH_STATE_ON", sinceMs: 0, closedAtMs: 0, opening: false }));
  if (name === "step42-unknown") sws[0] = { macroId: "mic", state: "SWITCH_STATE_UNKNOWN", sinceMs: 0, closedAtMs: 0, opening: false };   // the PC cannot tell about the mic
  const state = { macros: shown, states: sws, runs: [] };
  if (name === "step42-logos-chats") return { macros: state, chats: step42Chats(now), chatsRight: "given", scopes: [...ALL_SCOPES, "SCOPE_CHATS_READ"] };
  if (name === "step42-air" || name === "step42-air-sheet") return { macros: state, onAir: { mic: [], camera: [], micMuted: false, micUnknown: true, cameraUnknown: true } };
  return { macros: state };
}
