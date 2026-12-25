// The page for connecting: "join" (no PC known, or Connect again), "wait" (a link is being connected and the PC asks),
// "used", "no", "removed", and the scan pages: "scan" (the camera reads the code on the PC), "nocam" (the camera is not
// allowed) and "nocam-none" (no camera found). Built once; a view change only shows another page, moves the one field
// to where it is needed, and sets the words. The field keeps what was typed while the pages change.
import { h, button } from "../look/core.js";
import { homeScreenWay } from "../settings/home-screen.js";
import { cameraSupported, createCamera } from "./camera.js";
import {
  EMPTY_LINK_NOTE,
  NOT_THE_CODE,
  SCAN_NOTE_MS,
  cameraFailure,
  codeAction,
  joinView,
  noText,
  noteFor,
  scanBack,
  waitText,
} from "./model.js";

const PASTE_VIEWS = ["join", "used", "removed"];
const PASTE_WORDS = {
  join: "Or copy the link on the PC and paste it here.",
  used: "Or paste the new link here.",
  removed: "Or paste the link here.",
};
const STEPS = ["Open DrawerDeck on your PC.", "Scan the code it shows.", "Press Allow on the PC."];
// the scan mode on screen, and the page it shows
const SCAN_PAGES = { scan: "scan", denied: "nocam", none: "nocam-none" };
const HOW_TO_ALLOW = {
  android: "Tap the sign beside the address, then Permissions, and allow the camera.",
  apple: "Tap the sign beside the address, then Website Settings, and set Camera to Allow.",
};

const pic = (name, bad = false) => h("div", { class: bad ? "big bad" : "big", icon: name });

/**
 * The join page. `store` is the app's store (or its mock). `paint(state)` shows the view the state asks for; the
 * shell calls it whenever the store changes while this page is on screen. `leave()` stops the camera when the page is
 * left.
 */
export function createJoin({ store, win = globalThis.window, doc = globalThis.document, nav = globalThis.navigator }) {
  const field = h("input", {
    class: "field",
    type: "text",
    placeholder: "Paste the link here",
    "aria-label": "Link from the PC",
    autocomplete: "off",
    autocapitalize: "off",
    spellcheck: false,
    inputmode: "url",
  });
  const pasteWords = h("p", { class: "soft" });
  const note = h("p", { class: "note", role: "alert" });
  const supported = cameraSupported(nav);
  // the button that scans is the main one where the camera exists; without a camera, Connect is the main one
  const scanButton = button({ label: "Scan code", icon: "camera", color: "blue", lit: true, tap: startScan });
  scanButton.hidden = !supported;
  const connectButton = button({ label: "Connect", color: supported ? "slate" : "blue", lit: !supported, tap: connect });
  field.addEventListener("keydown", (event) => { if (event.key === "Enter") { event.preventDefault(); connect(); } });
  field.addEventListener("input", () => { emptyNote = false; });
  const slots = Object.fromEntries(PASTE_VIEWS.map((name) => [name, h("div", { class: "paste-slot" })]));
  // one paste block, moved to the page that needs it: what was typed stays in it
  const paste = h("div", { class: "paste" }, pasteWords,
    h("div", { class: "well" }, field),
    h("div", { class: "row" }, scanButton, connectButton),
    note);

  const waitName = h("p", { class: "soft" });
  const refusedWords = h("p", { class: "soft" });

  // the camera's picture: muted and inline, so that it starts on the phone by itself
  const video = h("video", { class: "cam-video", autoplay: true });
  video.muted = true;
  video.setAttribute("muted", "");
  video.setAttribute("playsinline", "");
  const scanNote = h("p", { class: "note", role: "alert" });
  const howToAllow = h("p", { class: "soft" });
  const apple = homeScreenWay({ userAgent: nav?.userAgent || "", maxTouchPoints: nav?.maxTouchPoints || 0 }) === "apple";
  const camera = createCamera({ video, nav, doc, win, onCode: takeCode, onFail: cameraFailed });

  const pages = {
    join: h("div", { class: "page" },
      h("h1", { tabIndex: -1 }, "Connect to your PC"),
      h("p", { class: "soft" }, "Then your buttons, music and touchpad show up here."),
      h("ol", {}, STEPS.map((text, i) => h("li", {}, h("span", { class: "n num" }, String(i + 1)), h("span", {}, text)))),
      slots.join),
    wait: h("div", { class: "page" },
      pic("desktop-tower"),
      h("h1", { tabIndex: -1 }, "Now press Allow on your PC"),
      waitName,
      h("div", { class: "wait", role: "status", "aria-label": "Waiting for your PC" }),
      h("div", { class: "row" }, button({ label: "Cancel", tap: () => store.cancelPairing() }))),
    used: h("div", { class: "page" },
      pic("warning", true),
      h("h1", { tabIndex: -1 }, "This code no longer works"),
      h("p", { class: "soft" }, "Each code connects one device. Your PC already shows a new one: scan that."),
      slots.used),
    no: h("div", { class: "page" },
      pic("warning", true),
      h("h1", { tabIndex: -1 }, "Your PC did not allow it"),
      refusedWords,
      h("div", { class: "row" }, button({ label: "Ask again", color: "blue", lit: true, tap: () => store.askAgain() }))),
    removed: h("div", { class: "page" },
      pic("device-mobile"),
      h("h1", { tabIndex: -1 }, "This device was removed"),
      h("p", { class: "soft" }, "It was taken off the list on your PC. To use it again, scan the code there."),
      slots.removed),
    scan: h("div", { class: "page" },
      h("h1", { tabIndex: -1 }, "Scan the code"),
      h("p", { class: "soft" }, "Point the camera at the code on your PC."),
      // the words of a refusal lie over the picture, so the layout does not move when they come
      h("div", { class: "cam" }, video, h("i"), h("i"), h("i"), h("i"), scanNote),
      h("div", { class: "row" }, button({ label: "Cancel", tap: leaveScan }))),
    nocam: h("div", { class: "page" },
      pic("camera"),
      h("h1", { tabIndex: -1 }, "The camera is not allowed"),
      howToAllow,
      h("p", { class: "soft" }, "Or open your Camera app and point it at the code on your PC. Then tap the link it shows."),
      h("div", { class: "row" },
        button({ label: "Back", tap: leaveScan }),
        button({ label: "Try again", color: "blue", lit: true, tap: startScan }))),
    "nocam-none": h("div", { class: "page" },
      pic("camera"),
      h("h1", { tabIndex: -1 }, "No camera found."),
      h("p", { class: "soft" }, "Open your Camera app and point it at the code on your PC. Then tap the link it shows."),
      h("div", { class: "row" }, button({ label: "Back", tap: leaveScan }))),
  };
  const el = h("div", { class: "join" }, Object.values(pages));
  for (const name of Object.keys(pages)) pages[name].hidden = true;

  let shown = null;
  let emptyNote = false;
  let scanning = null;      // null, or the scan mode on screen ("scan", "denied", "none")
  let scanEntry = false;    // a history entry the scan pushed is still there, so the device's Back can take it
  let pendingPair = null;   // a code read by the scan, paired once its history entry has been taken
  let noteTimer = null;
  let lastRefused = null;   // the text of the last code that was refused, kept in memory only and never shown

  function connect() {
    const value = field.value.trim();
    if (!value) {
      emptyNote = true;
      paint(store.getState());
      return;
    }
    emptyNote = false;
    store.pairFromLink(value);
  }

  function startScan() {
    if (!supported) return;
    if (!scanEntry) {
      // the device's Back then ends the scan, and does not leave the page
      win.history?.pushState(null, "", win.location.href);
      scanEntry = true;
    }
    scanning = "scan";
    lastRefused = null;
    setText(scanNote, "");
    paint(store.getState());
    camera.start();
  }

  // Cancel, Back and the page leaving: the camera stops and the join page comes back
  function leaveScan() {
    camera.stop();
    scanning = null;
    // the entry the scan pushed goes too, so the next Back press is the page's own
    if (scanEntry) {
      scanEntry = false;
      win.history?.back();
    }
    paint(store.getState());
  }

  /** The device's Back while the page is on screen. Returns true when Back is used up here, false when it goes on. */
  function back() {
    if (pendingPair !== null) {
      const text = pendingPair;
      pendingPair = null;
      store.pairFromLink(text);
      return true;
    }
    const state = store.getState();
    const action = scanBack({ scanning, entry: scanEntry, pairing: state.pairing });
    if (action === "pass") return false;
    scanEntry = false;
    if (action === "leave") {
      camera.stop();
      scanning = null;
      paint(state);
    }
    return true;
  }

  function cameraFailed(name) {
    camera.stop();
    scanning = cameraFailure(name) === "denied" ? "denied" : "none";
    paint(store.getState());
  }

  // A code was read: pairs, goes to another PC, or is refused and the camera goes on looking ("keep").
  function takeCode(text) {
    const action = codeAction(text, { host: win.location.host });
    if (action.kind === "go") {
      camera.stop();
      win.location.href = action.href;
      return undefined;
    }
    if (action.kind === "pair") {
      scanning = null;
      camera.stop();
      // the entry the scan pushed is taken first: pairing pushes its own entry, which Back must not take
      if (scanEntry) {
        scanEntry = false;
        pendingPair = text;
        win.history.back();
      } else {
        store.pairFromLink(text);
      }
      return undefined;
    }
    // the same refused code, still in view, does not show the words again: they show for SCAN_NOTE_MS, then go
    if (text !== lastRefused) {
      lastRefused = text;
      setText(scanNote, NOT_THE_CODE);
      clearTimeout(noteTimer);
      noteTimer = setTimeout(() => setText(scanNote, ""), SCAN_NOTE_MS);
    }
    return "keep";
  }

  function show(view) {
    const first = shown === null;
    shown = view;
    for (const name of Object.keys(pages)) pages[name].hidden = name !== view;
    if (PASTE_VIEWS.includes(view)) {
      slots[view].append(paste);
      pasteWords.textContent = PASTE_WORDS[view];
    }
    // the title gets the focus when the page changes, so a screen reader says where it is now
    if (!first) focusTitle(pages[view]);
  }

  // A tap sends mouse events after its press has ended, and they would take the focus from the title: the title
  // gets it once they have passed.
  function focusTitle(page) {
    const title = page.querySelector("h1");
    setTimeout(() => title?.focus({ preventScroll: true }), 0);
  }

  function paint(state) {
    // a link being connected takes the page: the camera is no longer needed
    if (state.pairing && scanning) scanning = null;
    const view = scanning ? SCAN_PAGES[scanning] : joinView({ pairing: state.pairing, word: state.connectWord, previous: shown ?? "join" });
    if (view !== "scan") camera.stop();
    if (view !== shown) show(view);
    if (view === "wait") setText(waitName, waitText(state.pairName));
    if (view === "no") setText(refusedWords, noText(state.connectWord));
    if (view === "nocam") setText(howToAllow, apple ? HOW_TO_ALLOW.apple : HOW_TO_ALLOW.android);
    if (PASTE_VIEWS.includes(view)) {
      setText(note, emptyNote ? EMPTY_LINK_NOTE : noteFor(state.connectWord));
    }
  }

  function setText(node, text) {
    if (node.textContent !== text) node.textContent = text;
  }

  // The shell calls this when the join page is left: the camera must not run behind another page.
  function leave() {
    camera.stop();
    scanning = null;
  }

  return { el, paint, leave, back };
}
