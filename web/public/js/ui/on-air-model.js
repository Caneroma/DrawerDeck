// On air as data: the line under the PC's name (the header, every page, and the calm clock), the rows of the On air sheet and
// the words of its mute key. The PC says which programs use the mic and the cameras (OnAir, deck.proto); the words are made here.
// While the PC is away the connection's own words stand, so the line is null then. Pure, no DOM. Tested in
// web/test/ui/on-air-model.test.js.
import { clockOf } from '../pc/network-model.js';

const NAME = 'A program';

const uses = (onAir) => ({ mic: onAir?.mic ?? [], camera: onAir?.camera ?? [] });

/** The line for what is on air now: { words, lamp, kind } with lamp 'on' (red), 'muted' (a hollow ring) or 'unknown' (an amber
 *  hollow ring: the PC cannot see the mic or a camera, and nothing else is on air), or null when nothing is on air or the PC is
 *  away. The app's own microphone is never in the list (the PC leaves it out). */
export function onAirLine(onAir, { online = true } = {}) {
  if (!online || !onAir) return null;
  const { mic, camera } = uses(onAir);
  const micLive = mic.length > 0 && !onAir.micMuted;
  const cam = camera.length > 0;
  if (micLive && cam) return { words: 'Mic and camera are on', lamp: 'on', kind: 'both' };
  if (micLive) return { words: 'Mic is on', lamp: 'on', kind: 'mic' };
  if (cam) return { words: 'Camera is on', lamp: 'on', kind: 'camera' };
  if (mic.length > 0) return { words: 'Mic is muted', lamp: 'muted', kind: 'muted' };
  if (onAir.micUnknown && onAir.cameraUnknown) return { words: 'Cannot see mic and camera', lamp: 'unknown', kind: 'unknown' };
  if (onAir.micUnknown) return { words: 'Cannot see the mic', lamp: 'unknown', kind: 'unknown' };
  if (onAir.cameraUnknown) return { words: 'Cannot see the camera', lamp: 'unknown', kind: 'unknown' };
  return null;
}

/** The rows of the On air sheet: one for each program, "Mic" or "Camera", its name and since when (this phone's clock). A device the
 *  PC cannot see gets a row "cannot tell" after them. */
export function onAirRows(onAir, { offsetMs = 0 } = {}) {
  const { mic, camera } = uses(onAir);
  const row = (label) => (use) => ({ label, text: `${use.program || NAME}, since ${clockOf(use.sinceMs, offsetMs)}` });
  const unseen = [...(onAir?.micUnknown && !mic.length ? [{ label: 'Mic', text: 'cannot tell' }] : []),
    ...(onAir?.cameraUnknown && !camera.length ? [{ label: 'Camera', text: 'cannot tell' }] : [])];
  return [...mic.map(row('Mic')), ...camera.map(row('Camera')), ...unseen];
}

/** The words of the mute key: the one it does next. */
export function muteWords(muted) {
  return muted ? 'Unmute my mic' : 'Mute my mic';
}

/** Whether the mute key is there: the mic is in use, or it is muted now (a camera alone has no mic to mute). */
export function showsMute(onAir) {
  return Boolean(onAir && (onAir.mic?.length > 0 || onAir.micMuted));
}
