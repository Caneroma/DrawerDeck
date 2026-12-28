// The pretended Discord of the pictures (`?mock=1&mockState=voice | voice-small | channels | alone | muted | alert | closed | notconn |
// looking`, and the tablet's `tab-...`; docs/mockups/step-31). One Friends page with the Voice tile and the keys of Discord, and the
// PC's Voice (STREAM_VOICE) as the pretended Discord has it. Invented people, servers and channels only. The mock store uses the
// same tables to answer Join, Mute, Deafen and Leave (core/mock-store.js), so the pictures and the presses agree.

const at = (row, column) => ({ row, column });
const base = { description: "", group: "", confirm: false, iconHash: "", isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], control: "CONTROL_INFO", icon: "", color: "#52CDEB", infoOf: "", high: 1, wide: 1, acts: false };

export const CHANNELS = Object.freeze([
  { id: "gaming", name: "Gaming", server: "Night Owls" },
  { id: "work", name: "Work", server: "Studio Crew" },
  { id: "lounge", name: "Lounge", server: "Night Owls" },
  { id: "music", name: "Music", server: "Studio Crew" },
]);
// who is inside each channel, and who of them is muted (invented names)
const ROSTER = {
  gaming: ["You", "Sam", "Alex", "Mira", "Jo", "Lee", "Noor", "Kit", "Ren"],   // "You" is the PC's own person (no id)
  work: ["Ana", "Bo"],
  lounge: ["Tomas", "Dani", "Ola", "Yui"],
  music: ["Ben"],
};
const MUTED = { gaming: ["Lee", "Kit"], work: [], lounge: [], music: [] };
// each person's volume for this PC (0 to 200, 100 normal): Kit is turned up
const VOLUME = { Kit: 140 };
// the PC's own sound settings as the pretended Discord has them (sent while "Mic and sound" is on)
const SOUND = { micLevel: 64, soundLevel: 120, pushToTalk: false };
// the invented pictures of some of them (Alex, Noor, Kit and the others have none): an SVG face in a colour, by the wire id
const PICTURE_OF = { Sam: "mock-pic-sam", Mira: "mock-pic-mira", Jo: "mock-pic-jo", Lee: "mock-pic-lee", Ana: "mock-pic-ana" };
const PICTURE_COLOUR = { "mock-pic-sam": "#FF7A66", "mock-pic-mira": "#AC93FF", "mock-pic-jo": "#52CDEB", "mock-pic-lee": "#FFBE55", "mock-pic-ana": "#4FD69A" };

/** The picture of a pretended person (`picture` is its wire id): { mime, data } as the PC sends it, or null. */
export function voicePictureOf(picture) {
  const colour = PICTURE_COLOUR[picture];
  if (!colour) return null;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><rect width="96" height="96" fill="${colour}"/>`
    + `<circle cx="48" cy="38" r="18" fill="#0E1628" opacity=".55"/><ellipse cx="48" cy="90" rx="34" ry="28" fill="#0E1628" opacity=".55"/></svg>`;
  return { mime: "image/svg+xml", data: new TextEncoder().encode(svg) };
}

// the channels as the PC lists them: the last two used first ("Gaming", then "Work"); `here` is the one in which the person is
function channelsOf(here) {
  return CHANNELS.map((c) => ({ id: c.id, name: c.name, server: c.server, inside: ROSTER[c.id].length, here: c.id === here }));
}

/** The Voice of the pretended Discord: `status` is a VOICE_STATE_* name; `channel` the channel id it is in. */
export function voiceOf({ status = "VOICE_STATE_ALONE", channel = null, muted = false, deafened = false, talk = [], sinceMs = 0, count, sound } = {}) {
  const inside = status === "VOICE_STATE_IN_CHANNEL" && channel;
  const people = inside ? ROSTER[channel].slice(0, count).map((name) => {
    const me = name === "You";
    return { id: me ? "" : `p-${name.toLowerCase()}`, name, talks: talk.includes(name), muted: MUTED[channel].includes(name), me, picture: PICTURE_OF[name] ?? "", volume: VOLUME[name] ?? 100, hushed: false };
  }) : [];
  const chosen = inside ? CHANNELS.find((c) => c.id === channel) : null;
  return {
    state: status,
    channel: chosen?.name ?? "",
    server: chosen?.server ?? "",
    sinceMs: inside ? sinceMs : 0,
    people,
    muted,
    deafened,
    channels: channelsOf(inside ? channel : null),
    ...(sound ? { sound: { ...sound } } : {}),
  };
}

/** The people who talk now: one of the unmuted, now and then a second one. `pick` is Math.random (tests pass their own). */
export function talkingPeople(voice, pick = Math.random) {
  if (voice?.state !== "VOICE_STATE_IN_CHANNEL") return voice;
  const pool = voice.people.filter((p) => !p.muted).map((p) => p.name);
  if (pool.length === 0) return voice;
  const first = pool[Math.floor(pick() * pool.length)];
  const talk = [first];
  if (pick() < 0.35) talk.push(pool[Math.floor(pick() * pool.length)]);
  return { ...voice, people: voice.people.map((p) => ({ ...p, talks: talk.includes(p.name) })) };
}

// the keys of Discord: ordinary app buttons; their presses are the PC's (mock-store runMacro)
export const DISCORD_KEYS = Object.freeze({ "dc-mute": "mute", "dc-deaf": "deaf", "dc-leave": "leave", "dc-work": "work", "dc-lounge": "lounge" });

/** The words and lamps of the Discord keys for a Voice (MacroState.info): lit while the state is on. */
export function discordStates(voice, now) {
  const sound = voice?.sound ? soundStates(voice, now) : [];
  const inCh = voice?.state === "VOICE_STATE_IN_CHANNEL" || voice?.state === "VOICE_STATE_ALONE";
  const here = voice?.state === "VOICE_STATE_IN_CHANNEL" ? voice.channel : null;
  const dim = inCh ? {} : { dimmed: true };   // the PC is not connected to Discord: the keys lie flat
  const reading = (extra) => ({ value: "", line: "", kind: "INFO_KIND_OK", atMs: now, ...dim, ...extra });
  const inside = (id) => ROSTER[id].length;
  const rests = (off) => (inCh && off ? { tone: "INFO_TONE_FAILED" } : {});   // muted, sound off: the key rests dark red
  const join = (id, name) => ({ macroId: `dc-${id}`, info: reading(here === id ? { label: name, lit: true, value: "You are in" } : { label: name, value: `${inside(id)} inside` }) });
  return [
    { macroId: "dc-mute", info: reading({ lit: inCh && !voice.muted, line: inCh ? (voice.muted ? "Muted" : "Mic on") : "", ...rests(voice?.muted) }) },
    { macroId: "dc-deaf", info: reading({ lit: inCh && !voice.deafened, line: inCh ? (voice.deafened ? "Deafened" : "Sound on") : "", ...rests(voice?.deafened) }) },
    { macroId: "dc-leave", info: reading({ line: "" }) },
    join("work", "Work"),
    join("lounge", "Lounge"),
    ...sound,
  ];
}

// the sound keys (the PC's Discord buttons for the levels, the devices and the three switches); the level's text is the PC's own (120%)
function soundStates(voice, now) {
  const reading = (extra) => ({ value: "", line: "", kind: "INFO_KIND_OK", atMs: now, ...extra });
  const s = voice.sound;
  const on = (flag) => (flag ? "SWITCH_STATE_ON" : "SWITCH_STATE_OFF");
  return [
    { macroId: "dc-mic-level", state: "SWITCH_STATE_ON", value: s.micLevel / 100, info: reading({ label: "Input Volume", value: `${s.micLevel}%`, lit: !voice.muted }) },
    { macroId: "dc-sound-level", state: "SWITCH_STATE_ON", value: s.soundLevel / 200, info: reading({ label: "Output Volume", value: `${s.soundLevel}%`, lit: !voice.deafened }) },
    { macroId: "dc-mic-device", state: "SWITCH_STATE_ON", chosen: 1 },
    { macroId: "dc-sound-device", state: "SWITCH_STATE_ON", chosen: 2 },
    { macroId: "dc-push", state: on(s.pushToTalk), info: reading({ label: "Push to Talk", value: s.pushToTalk ? "On" : "Voice Activity", lit: s.pushToTalk }) },
  ];
}

// the sound keys of the Friends page: two levels, two devices and the three switches (2 by 1 each)
function soundMacros() {
  const group = "Friends";
  const key = (id, label, icon, color, place, extra) => ({ ...base, id, label, icon: `:${icon}`, color, acts: true, place, wide: 2, high: 1, group, ...extra });
  const devices = [{ id: 1, label: "USB Headset", icon: "" }, { id: 2, label: "Desk Speakers", icon: "" }];
  return [
    key("dc-mic-level", "Input Volume", "microphone", "#4FD69A", at(0, 0), { control: "CONTROL_WHEEL" }),
    key("dc-sound-level", "Output Volume", "headphones", "#52CDEB", at(0, 2), { control: "CONTROL_WHEEL" }),
    key("dc-mic-device", "Input Device", "microphone", "#4FD69A", at(1, 0), { control: "CONTROL_ONE_OF_A_FEW", choices: devices }),
    key("dc-sound-device", "Output Device", "headphones", "#52CDEB", at(1, 2), { control: "CONTROL_ONE_OF_A_FEW", choices: devices }),
    key("dc-push", "Push to Talk", "hand-palm", "#4FD69A", at(2, 0), { control: "CONTROL_INFO", isSwitch: true, onWord: "On", offWord: "Voice Activity" }),
  ];
}

function discordMacros(keys, voiceWide, voiceHigh, voiceAt) {
  const voice = { ...base, id: "voice", label: "Discord", control: "CONTROL_VOICE", color: "#AC93FF", place: voiceAt, wide: voiceWide, high: voiceHigh, group: "Friends" };
  const made = {
    mute: ["dc-mute", "Mute", "microphone", "#4FD69A"],
    deaf: ["dc-deaf", "Deafen", "headphones", "#4FD69A"],
    leave: ["dc-leave", "Leave", "phone-disconnect", "#FF7A66"],
    work: ["dc-work", "Work", "speaker-high", "#74A8FF"],
    lounge: ["dc-lounge", "Lounge", "speaker-high", "#52CDEB"],
  };
  const keyed = Object.entries(keys).map(([which, cell]) => {
    const [id, label, icon, color] = made[which];
    return { ...base, id, label, icon: `:${icon}`, color, acts: true, place: at(...cell), group: "Friends" };
  });
  return [voice, ...keyed];
}

// the other pages of the deck, as on the mock-up (Everyday, Work): a few keys each, so that the tabs are the same
function otherPages() {
  const k = (group, id, label, icon, color, row, column) => ({ ...base, id, label, icon: `:${icon}`, color, group, place: at(row, column), control: "CONTROL_BUTTON", acts: false });
  return [
    k("Everyday", "ev-shot", "Screenshot", "image", "#D5DDEE", 0, 0), k("Everyday", "ev-web", "Browser", "globe", "#74A8FF", 0, 1),
    k("Everyday", "ev-files", "Files", "folder", "#FFBE55", 0, 2), k("Everyday", "ev-mail", "Mail", "envelope-simple", "#74A8FF", 0, 3),
    k("Work", "wk-code", "Editor", "code", "#74A8FF", 0, 0), k("Work", "wk-term", "Terminal", "terminal-window", "#D5DDEE", 0, 1),
  ];
}

// the keys are [row, column] of the deck's 4 columns; the Voice tile is 4 by 2 at the top (2 by 1 in the small picture)
const WIDE = { mute: [2, 0], deaf: [2, 1], leave: [2, 2], work: [2, 2] };
const SMALL = { mute: [0, 2], deaf: [0, 3], leave: [1, 0], work: [1, 1] };
const SCENES = {
  voice: { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", keys: { mute: WIDE.mute, deaf: WIDE.deaf, work: WIDE.work } },
  "voice-one": { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", count: 1, keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  "voice-three": { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", count: 3, keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  "voice-small": { kind: "small", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", keys: SMALL },
  channels: { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", keys: { mute: WIDE.mute, deaf: WIDE.deaf, work: WIDE.work } },
  alone: { kind: "tile", status: "VOICE_STATE_ALONE", keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  muted: { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", muted: true, deafened: true, keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  alert: { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave }, alerts: true },
  closed: { kind: "tile", status: "VOICE_STATE_CLOSED", keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  notconn: { kind: "tile", status: "VOICE_STATE_NOT_CONNECTED", keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  looking: { kind: "tile", status: "VOICE_STATE_LOOKING", keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  "sound-keys": { kind: "sound", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", keys: {} },
  "closed-small": { kind: "small", status: "VOICE_STATE_CLOSED", keys: SMALL },
  "notconn-small": { kind: "small", status: "VOICE_STATE_NOT_CONNECTED", keys: SMALL },
  "alone-small": { kind: "small", status: "VOICE_STATE_ALONE", keys: SMALL },
  hidden: { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", hidden: true, keys: { mute: WIDE.mute, deaf: WIDE.deaf, leave: WIDE.leave } },
  "hidden-small": { kind: "small", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", hidden: true, keys: SMALL },
  // "Mic and sound" off on the PC (muteOff), "Join and leave channels" off (joinOff), both
  "mic-off": { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", muteOff: true, keys: { leave: WIDE.leave } },
  "join-off": { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", joinOff: true, keys: { mute: WIDE.mute, deaf: WIDE.deaf } },
  "both-off": { kind: "tile", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", muteOff: true, joinOff: true, keys: {} },
  "mic-off-small": { kind: "small", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", muteOff: true, keys: SMALL },
  "join-off-small": { kind: "small", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", joinOff: true, keys: SMALL },
  "both-off-small": { kind: "small", status: "VOICE_STATE_IN_CHANNEL", channel: "gaming", muteOff: true, joinOff: true, keys: SMALL },
};
const FOUR = { mute: [2, 0], deaf: [2, 1], work: [2, 2], lounge: [2, 3] };
const TABLET = {
  "tab-voice": { ...SCENES.voice, keys: FOUR },
  "tab-channels": { ...SCENES.channels, keys: FOUR },
  "tab-alert": { ...SCENES.alert, keys: FOUR },
  "tab-closed": { ...SCENES.closed, keys: { mute: [2, 0], deaf: [2, 1], leave: [2, 2] } },
  "tab-notconn": { ...SCENES.notconn, keys: { mute: [2, 0], deaf: [2, 1], leave: [2, 2] } },
  "tab-looking": { ...SCENES.looking, keys: { mute: [2, 0], deaf: [2, 1], leave: [2, 2] } },
  "tab-hidden": { ...SCENES.hidden, keys: FOUR },
  "tab-mic-off": { ...SCENES["mic-off"], keys: FOUR },
  "tab-join-off": { ...SCENES["join-off"], keys: FOUR },
  "tab-both-off": { ...SCENES["both-off"], keys: FOUR },
};

/** The state a picture starts from (`name` is the mockState): { macros, voice, alerts?, scopes? }, or null for another name. */
export function voiceState(name, now = Date.now()) {
  const scene = SCENES[name] ?? TABLET[name];
  if (!scene) return null;
  const sinceMs = now - 754_000;
  // "Mic and sound" off on the PC sends no sound
  const sound = scene.muteOff ? undefined : SOUND;
  const seen = voiceOf({ status: scene.status, channel: scene.channel, muted: scene.muted === true, deafened: scene.deafened === true, talk: scene.channel ? ["Sam"] : [], sinceMs, count: scene.count, sound });
  // "Who is in my channel" off: the PC counts and lists nobody
  const hiddenPeople = scene.hidden === true ? { ...seen, peopleHidden: true, people: [], channels: seen.channels.map((c) => ({ ...c, inside: 0 })) } : seen;
  // as the PC sends it: with joining off it lists no channel, and the two switches come as they are set on the PC
  const voice = { ...hiddenPeople, muteOff: scene.muteOff === true, joinOff: scene.joinOff === true, channels: scene.joinOff ? [] : hiddenPeople.channels };
  const keyset = scene.keys;
  const tile = scene.kind === "small" ? { voiceWide: 2, voiceHigh: 1, voiceAt: at(0, 0) } : { voiceWide: 4, voiceHigh: 2, voiceAt: at(0, 0) };
  const macros = [...(scene.kind === "sound" ? soundMacros() : discordMacros(keyset, tile.voiceWide, tile.voiceHigh, tile.voiceAt)), ...otherPages()];
  const states = discordStates(voice, now);
  const alerts = scene.alerts ? { alerts: discordAlerts(now) } : undefined;
  return {
    macros: { macros, runs: [], states },
    voice,
    ...(alerts ? { alerts } : {}),
  };
}

/** The Discord alerts of the picture: a mention that waits, a message. */
export function discordAlerts(now = Date.now()) {
  const MIN = 60_000;
  return [
    { id: 21, source: "Discord", what: "mentioned", name: "Sam mentioned you", needsYou: true, sinceMs: now - 2 * MIN },
    { id: 22, source: "Discord", what: "says", name: "Message from Alex", needsYou: false, sinceMs: now - 7 * MIN },
    { id: 23, source: "Button", what: "failed", name: "Tests", needsYou: false, sinceMs: now - 4 * MIN },
  ];
}
