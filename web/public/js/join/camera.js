// The camera for "Scan code". It asks for the back camera, reads the middle square of each picture with the QR reader
// (join/qr-read.js), and tries again as soon as the last try is done, at most 8 times a second. It stops at once when
// a code is taken, on Cancel or Back, when the page is left, and it stops while the page is in the background and
// starts again when it comes back. No picture is kept or sent: the pixels live in one small canvas for one try.
import { readQr } from "./qr-read.js";
import { SCAN_GAP_MS } from "./model.js";

const CONSTRAINTS = { video: { facingMode: "environment", width: { ideal: 1280 }, height: { ideal: 1280 } } };
const MAX_SIDE = 720;   // the square that is read, at most, in pixels

const now = () => (globalThis.performance?.now ? performance.now() : Date.now());

/** Whether this browser offers the camera at all (a page that is not secure, or an old browser, does not). */
export function cameraSupported(nav = globalThis.navigator) {
  return Boolean(nav?.mediaDevices?.getUserMedia);
}

/**
 * `video` is the page's <video> element (muted, playsinline). `onCode(text)` gets each code that is read and returns
 * 'keep' to go on looking, or anything else to stop. `onFail(name)` gets the name of a failed request for the camera.
 * `start()` asks for the camera and starts the tries, `stop()` ends them and stops the tracks, `pause()` only stops
 * the tracks, while the page is in the background. `read` and `schedule` can be replaced by tests.
 */
export function createCamera({
  video,
  onCode,
  onFail,
  nav = globalThis.navigator,
  doc = globalThis.document,
  win = globalThis.window,
  read = readQr,
  schedule = (fn, ms) => setTimeout(fn, ms),
}) {
  const canvas = doc.createElement("canvas");
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  let stream = null;      // the tracks while the camera is on
  let wanted = false;     // a scan is on: the camera goes on again when the page comes back
  let asking = false;     // the browser is asking for the camera now: one question at a time
  let timer = null;

  async function start() {
    wanted = true;
    // a question still open is the answer to this start too, so no second one is asked
    if (stream || asking || !nav?.mediaDevices?.getUserMedia) return;
    let got;
    asking = true;
    try {
      got = await nav.mediaDevices.getUserMedia(CONSTRAINTS);
    } catch (error) {
      asking = false;
      if (wanted) {
        wanted = false;
        onFail?.(error?.name);
      }
      return;
    }
    asking = false;
    // Cancel, Back or leaving came while the browser asked: the tracks are not wanted any more
    if (!wanted || doc.hidden) {
      stopTracks(got);
      return;
    }
    stream = got;
    video.srcObject = stream;
    try {
      await video.play();
    } catch {
      // the picture starts by itself on most browsers; the tries wait for a picture either way
    }
    tick();
  }

  function tick() {
    clearTimeout(timer);
    timer = null;
    if (!stream || !wanted) return;
    const began = now();
    const text = tryOnce();
    if (text !== null && onCode?.(text) !== "keep") {
      stop();
      return;
    }
    timer = schedule(tick, Math.max(0, SCAN_GAP_MS - (now() - began)));
  }

  // One try: the middle square of the picture, at most MAX_SIDE pixels, read for a code. null when there is none.
  function tryOnce() {
    const vw = video.videoWidth, vh = video.videoHeight;
    if (!vw || !vh || video.readyState < 2) return null;
    const side = Math.min(vw, vh), size = Math.min(MAX_SIDE, side);
    if (canvas.width !== size) {
      canvas.width = size;
      canvas.height = size;
    }
    ctx.drawImage(video, (vw - side) / 2, (vh - side) / 2, side, side, 0, 0, size, size);
    const { data } = ctx.getImageData(0, 0, size, size);
    return read({ data, width: size, height: size });
  }

  // Ends the scan: no more tries, the tracks stopped, the picture let go.
  function stop() {
    wanted = false;
    pause();
  }

  // Stops the tracks but keeps a wanted scan: the page is in the background, or the scan is between two starts.
  function pause() {
    clearTimeout(timer);
    timer = null;
    if (stream) {
      stopTracks(stream);
      stream = null;
    }
    if (video) video.srcObject = null;
  }

  function onVisibility() {
    if (doc.hidden) pause();
    else if (wanted) start();
  }

  doc.addEventListener("visibilitychange", onVisibility);
  win?.addEventListener?.("pagehide", stop);

  return {
    start,
    stop,
    get running() {
      return stream !== null;
    },
    get wanted() {
      return wanted;
    },
  };
}

function stopTracks(s) {
  for (const track of s.getTracks()) track.stop();
}
