// The shape of the app state and the stream names. Shared by the store and the mock store so
// both start from the same empty state.

export const STREAM_NAMES = Object.freeze({
  usage: "STREAM_USAGE",
  system: "STREAM_SYSTEM",
  macros: "STREAM_MACROS",
  media: "STREAM_MEDIA",
  config: "STREAM_CONFIG",
});

export function initialState() {
  return {
    connection: "idle",
    error: null,
    hostName: null,
    hostId: null,
    deviceId: null,
    scopes: [],
    layout: null,
    usage: null,
    system: null,
    macros: null,
    media: null,
    mediaReceivedAtMs: null,
    rttMs: null,
    usageRefreshLocks: {},
    watchErrors: {},
    pairHandoff: null,
  };
}
