// Scripted data for the mock store: the same shapes the codec produces, with plausible values.
// Used by UI tests and the screenshot harness. Nothing here comes from a real PC.

import { DEFAULT_LAYOUT } from "./layout.js";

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
    netRxBytesPerSec: 185_000,
    netTxBytesPerSec: 24_000,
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
  };
}

export function sampleMacros(now = Date.now()) {
  return {
    macros: [
      { id: "open-docs", label: "Open docs", description: "Opens the docs folder", group: "Work", icon: "D", color: "#5EEAD4", confirm: false },
      { id: "standup", label: "Standup", description: "Starts the call", group: "Work", icon: "S", color: "#A78BFA", confirm: false },
      { id: "lock", label: "Lock PC", description: "Locks the screen", group: "", icon: "L", color: "#FBBF24", confirm: false },
      { id: "restart", label: "Restart", description: "Restarts the PC", group: "", icon: "R", color: "#F87171", confirm: true },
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

export function sampleMedia(now = Date.now()) {
  return {
    timestampMs: now,
    available: true,
    unavailableReason: "",
    players: [
      { id: "spotify", name: "Spotify", state: "PLAYBACK_STATE_PLAYING" },
      { id: "browser", name: "Browser", state: "PLAYBACK_STATE_PAUSED" },
    ],
    activePlayerId: "spotify",
    title: "Night Drive",
    artist: "DrawerDeck",
    album: "Sample",
    artworkId: "",
    state: "PLAYBACK_STATE_PLAYING",
    positionMs: 61_000,
    durationMs: 215_000,
    positionUpdatedAtMs: now,
    canControl: true,
    canSeek: true,
    canNext: true,
    canPrevious: true,
    canShuffle: true,
    canRepeat: true,
    shuffle: false,
    repeat: "REPEAT_MODE_OFF",
    volume: 0.5,
    muted: false,
  };
}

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
    macros: sampleMacros(now),
    media: sampleMedia(now),
    mediaReceivedAtMs: now,
    rttMs: 23,
    usageRefreshLocks: {},
    watchErrors: {},
  };
}
