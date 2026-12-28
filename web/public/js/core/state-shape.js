// The shape of the app state and the stream names. Shared by the store and the mock store so
// both start from the same empty state.

export const STREAM_NAMES = Object.freeze({
  usage: "STREAM_USAGE",
  system: "STREAM_SYSTEM",
  macros: "STREAM_MACROS",
  media: "STREAM_MEDIA",
  config: "STREAM_CONFIG",
  chats: "STREAM_CHATS",
  timers: "STREAM_TIMERS",
  alerts: "STREAM_ALERTS",
  chatAsks: "STREAM_CHAT_ASKS",
  micLevel: "STREAM_MIC_LEVEL",
  speedTest: "STREAM_SPEED_TEST",
  onAir: "STREAM_ON_AIR",
  network: "STREAM_NETWORK",
  voice: "STREAM_VOICE",
  front: "STREAM_FRONT",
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
    chats: null,         // the last ChatList: { chats: [...] } in the PC's order; null while the stream is not watched
    chatPrograms: [],    // the AI programs the PC found, { name, on } each (the last HostConfig; [] from a PC that sends none)
    chatsRight: null,    // what the PC said to the chats stream on this connection: given, missing (no right), older (no stream)
    timers: null,        // the last TimerList the PC sent, while the timers are watched (deck/timer-model.js counts them)
    timersAt: null,      // this device's performance.now() when that list came: the countdown starts from it
    alerts: null,        // the alerts to show: the PC's last AlertList with a waiting ask's own alert in it (deck/ask-alert.js)
    pcAlerts: null,      // the PC's last AlertList as it sent it, shown ones only; the asks' alerts are added to it
    chatAsks: null,      // the last ChatAskList the PC sent, while the asks are watched (deck/answer-sheet.js); null when not watched
    chatAsksAt: null,    // this device's performance.now() when that list came: the time an ask has left counts from it
    micLevel: null,      // the last MicLevel the PC sent, while the mic level is watched (deck/mic-level-model.js); level unset when the PC claims none
    speedTest: null,     // the last SpeedTest the PC sent, while the speed test is watched (the sheet of the PC page); null otherwise
    network: null,       // the PC's NetworkReading (its own stream, watched while the Network box is on the PC page): null otherwise
    voice: null,         // the PC's Voice (its Discord channel), while the voice is watched (deck/voice-model.js); null otherwise
    front: null,         // the FrontDeck the PC sent while it is watched: the deck and program in front (deck/follow.js); null otherwise
    onAir: null,         // the last OnAir the PC sent, while it is watched (the header line, the On air sheet, the calm clock)
    rttMs: null,
    pcClockOffsetMs: 0,   // the PC's clock minus this phone's, from the sign-in; the PC's times are read with it
    usageRefreshLocks: {},
    watchErrors: {},
    pairing: false,      // a link is being connected: the page for connecting shows the wait
    pairName: null,      // the name this device sends while it pairs, quoted on the wait page
    connectWord: null,   // the last reason, one word: used, refused, no-answer, storage, removed, bad-link, unreachable, browser
  };
}
