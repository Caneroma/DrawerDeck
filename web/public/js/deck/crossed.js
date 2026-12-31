// The picture of a switch or key that is off, crossed out. Five pictures have a crossed one of their own; every other
// picture (headphones, too) keeps its picture and gets one line across it, drawn by the CSS (`.slashed`, css/look.css).
// Pure: tested in web/test/deck/crossed.test.js.

const OWN = {
  microphone: 'microphone-slash', 'video-camera': 'video-camera-slash', bell: 'bell-slash',
  'speaker-high': 'speaker-slash', 'speaker-low': 'speaker-slash', 'bell-slash': 'bell:o',
};

/** `{ icon, slash }`: the picture to draw, and whether a line goes across it. */
export function crossedOf(icon) {
  if (Object.hasOwn(OWN, icon)) return { icon: OWN[icon], slash: false };
  return { icon, slash: true };
}
