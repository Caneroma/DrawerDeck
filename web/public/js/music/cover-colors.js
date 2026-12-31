// The colors of a media card, from the pixels of its cover: they vote for a hue, the strongest one wins. From it a deep
// shade and the card's ground (white text reads on both), a key color and a light one for Play. Pure; tested in
// web/test/music/cover-colors.test.js.

const GREY = Object.freeze({ h: 220, s: 22 });   // a cover without color stays grey-blue

/** `data` is RGBA, 40 x 40 pixels of the cover. Returns { h, s }: a hue and a saturation of 0 to 62. */
export function coverColor(data) {
  const bins = Array.from({ length: 24 }, () => ({ w: 0, x: 0, y: 0, s: 0 }));
  for (let i = 0; i < data.length; i += 4) {
    const r = data[i] / 255, g = data[i + 1] / 255, b = data[i + 2] / 255;
    const hi = Math.max(r, g, b), ch = hi - Math.min(r, g, b);
    if (ch < .12) continue;
    let h = hi === r ? ((g - b) / ch) % 6 : hi === g ? (b - r) / ch + 2 : (r - g) / ch + 4;
    h = (h * 60 + 360) % 360;
    const bin = bins[Math.floor(h / 15)], a = h * Math.PI / 180;
    bin.w += ch; bin.x += Math.cos(a) * ch; bin.y += Math.sin(a) * ch; bin.s += ch * ch;
  }
  const best = bins.reduce((a, b) => (b.w > a.w ? b : a));
  if (best.w < 20) return { ...GREY };
  return { h: (Math.atan2(best.y, best.x) * 180 / Math.PI + 360) % 360, s: Math.min(62, 34 + 40 * best.s / best.w) };
}

/** The card's CSS values for a color. */
export function cardColors({ h, s }) {
  const c = (sat, l, alpha) => `hsl(${h.toFixed(0)} ${sat.toFixed(0)}% ${l}%${alpha ? ` / ${alpha}` : ''})`;
  return {
    '--m-deep': c(s, 13),
    '--m-ground': c(s, 19),
    '--m-veil': c(s, 19, .84),
    '--m-top': c(s, 13, .72),
    '--m-lip': c(s, 9),
    '--m-key': c(s * .8, 36),
    '--m-light': c(Math.min(92, s + 26), 80),
  };
}
