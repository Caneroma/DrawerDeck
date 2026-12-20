// CPU sparkline: the history rule (60 samples, clamped to 0 to 100) and the point and curve maths,
// all pure. drawSparkline is the only DOM part and draws onto a canvas with the theme colours.
export const HISTORY_LENGTH = 60;
const PAD_PX = 3;
const LINE_PX = 2;
const DOT_PX = 2.5;

export function pushSample(history, value, max = HISTORY_LENGTH) {
  const safe = Number.isFinite(value) ? Math.min(100, Math.max(0, value)) : 0;
  const next = [...history, safe];
  return next.length > max ? next.slice(next.length - max) : next;
}

// Points for the history in a box of width x height. The newest sample is at the right edge.
export function sparklinePoints(history, width, height, pad = PAD_PX) {
  if (history.length === 0) return [];
  const usableWidth = Math.max(1, width - pad * 2);
  const usableHeight = Math.max(1, height - pad * 2);
  const yFor = (value) => height - pad - (Math.min(100, Math.max(0, value)) / 100) * usableHeight;
  if (history.length === 1) return [{ x: width - pad, y: yFor(history[0]) }];
  return history.map((value, index) => ({
    x: pad + (usableWidth * index) / (history.length - 1),
    y: yFor(value),
  }));
}

// Quadratic curve segments through the midpoints of the points, the same curve as the Android
// sparkline. Each segment is { cx, cy, x, y } ending at (x, y).
export function curveSegments(points) {
  if (points.length < 2) return [];
  const segments = [];
  for (let index = 1; index < points.length - 1; index += 1) {
    const control = points[index];
    const next = points[index + 1];
    segments.push({ cx: control.x, cy: control.y, x: (control.x + next.x) / 2, y: (control.y + next.y) / 2 });
  }
  const last = points[points.length - 1];
  segments.push({ cx: null, cy: null, x: last.x, y: last.y });
  return segments;
}

export function drawSparkline(canvas, history, colours = {}) {
  const ctx = canvas.getContext?.('2d');
  if (!ctx) return;
  const cssWidth = canvas.clientWidth || 1;
  const cssHeight = canvas.clientHeight || 1;
  const dpr = globalThis.devicePixelRatio || 1;
  canvas.width = Math.round(cssWidth * dpr);
  canvas.height = Math.round(cssHeight * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, cssWidth, cssHeight);

  ctx.strokeStyle = colours.baseline ?? 'rgba(243, 241, 232, 0.2)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, cssHeight - 1);
  ctx.lineTo(cssWidth, cssHeight - 1);
  ctx.stroke();

  const points = sparklinePoints(history, cssWidth, cssHeight);
  if (points.length === 0) return;
  const ink = colours.ink ?? '#F3F1E8';
  ctx.fillStyle = ink;
  ctx.strokeStyle = ink;
  if (points.length === 1) {
    ctx.beginPath();
    ctx.arc(points[0].x, points[0].y, DOT_PX, 0, Math.PI * 2);
    ctx.fill();
    return;
  }
  ctx.lineWidth = LINE_PX;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  for (const segment of curveSegments(points)) {
    if (segment.cx === null) ctx.lineTo(segment.x, segment.y);
    else ctx.quadraticCurveTo(segment.cx, segment.cy, segment.x, segment.y);
  }
  ctx.stroke();
  const last = points[points.length - 1];
  ctx.beginPath();
  ctx.arc(last.x, last.y, DOT_PX, 0, Math.PI * 2);
  ctx.fill();
}
