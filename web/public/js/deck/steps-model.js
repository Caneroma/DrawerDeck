// A button of several steps: what its key says while its run goes (1 of 4, the step's name, the line along its foot), that it
// is done for two seconds, that a step stopped it (the red lamp, "Stopped at step 3"), and what its sheet lists and offers.
// The steps come with the PC's run (MacroRun.steps). Words are the PC's own, shown as text. Pure: tested in
// web/test/deck/steps-model.test.js.

export const DONE_MS = 2000;   // Done shows this long after the PC says the run ended (the PC's clock)

const RUNNING = 'MACRO_RUN_STATE_RUNNING';
const SUCCEEDED = 'MACRO_RUN_STATE_SUCCEEDED';
const ENDED_BAD = new Set(['MACRO_RUN_STATE_FAILED', 'MACRO_RUN_STATE_TIMED_OUT']);
const NONE = Object.freeze({ state: 'none', word: '', sentence: '', index: 0, total: 0, name: '', progress: 0, lamp: false, sheet: false });

/** The newest run of the button `macroId` that has steps, or null. `runs` is the PC's list of runs. */
export function latestStepsRun(runs, macroId) {
  let best = null;
  for (const run of runs ?? []) {
    if (run.macroId !== macroId || !run.steps?.length) continue;
    if (!best || (run.startedAtMs ?? 0) >= (best.startedAtMs ?? 0)) best = run;
  }
  return best;
}

// the step a run is on, counted from 1: the running one, else the first one that is not done
function onStep(steps) {
  const running = steps.findIndex((s) => s.state === 'RUN_STEP_STATE_RUNNING');
  if (running >= 0) return running + 1;
  // a run that starts at a later step: the steps before it are skipped, and the first one still waiting is the one it is on
  const waiting = steps.findIndex((s) => s.state === 'RUN_STEP_STATE_WAITING');
  if (waiting >= 0) return waiting + 1;
  const done = steps.filter((s) => s.state === 'RUN_STEP_STATE_DONE').length;
  return Math.min(steps.length, done + 1);
}

/**
 * What the key of a steps button says. `run` is the run that counts (latestStepsRun) and `seen` says this device saw it run
 * (a run that ended before the page looked is not news). `refused` is the PC's sentence when it would not start the run
 * (NOT_READY): nothing ran. `pcNow` is the PC's clock. Returns { state: 'none' | 'running' | 'done' | 'stopped' | 'notready',
 * word, sentence, index, total, name, progress (0 to 1), lamp, sheet }.
 */
export function stepsView({ run = null, pcNow = 0, seen = false, refused = '', names = [] } = {}) {
  // a press the PC refused for a step that cannot work says so, until the next press (the run that counts is older);
  // `nothing` says the sheet lists the steps and that nothing ran (an older PC sends no names: the sentence only)
  if (refused) return { ...NONE, state: 'notready', word: 'Not ready', sentence: String(refused), lamp: true, sheet: true, nothing: names.length > 0 };
  if (!run || !seen || !run.steps?.length) return { ...NONE };
  const steps = run.steps, total = steps.length;
  if (run.state === RUNNING) {
    const index = onStep(steps);
    const name = steps[index - 1].name;
    return { ...NONE, state: 'running', word: `${index} of ${total}, ${name}`, index, total, name, progress: index / total };
  }
  if (run.state === SUCCEEDED) {
    const fresh = run.finishedAtMs > 0 && pcNow - run.finishedAtMs < DONE_MS;
    return fresh ? { ...NONE, state: 'done', word: 'Done', total, progress: 1 } : { ...NONE };
  }
  if (ENDED_BAD.has(run.state)) {
    const failed = steps.findIndex((s) => s.state === 'RUN_STEP_STATE_FAILED');
    const index = failed >= 0 ? failed + 1 : onStep(steps);
    const name = steps[index - 1].name;
    if (run.stopped) return { ...NONE, state: 'stopped', word: 'You stopped it', index, total, name, progress: index / total, sheet: true };
    return { ...NONE, state: 'stopped', word: `Stopped at step ${index}`, index, total, name, progress: index / total, lamp: true, sheet: true };
  }
  return { ...NONE };
}

/**
 * What a steps button says to the screen reader's line, once: `accepted` is a press the PC accepted ("Sent", whatever the run
 * shows yet); a run that is running or not shown says nothing and clears what was said, so that the next Done or stop is news
 * again. `prev` is the key said last (null for none). Returns { next, say }: `say` is the words, or null for nothing to say.
 */
export function stepsSayOf(prev, view, accepted = false) {
  if (accepted) return { next: 'sent', say: 'Sent' };
  const state = view?.state;
  if (state === 'running' || state === 'none' || !state) return { next: null, say: null };
  let key = null, say = null;
  if (state === 'done') { key = 'done'; say = 'Done'; }
  else if (state === 'notready') { key = 'notready'; say = 'Not ready'; }
  else if (state === 'stopped') {
    key = view.word === 'You stopped it' ? 'you' : `stopped:${view.word}`;
    say = view.word;
  }
  if (!key) return { next: prev ?? null, say: null };
  if (key === prev) return { next: prev, say: null };
  return { next: key, say };
}

/** The sheet's rows: each step with its name, a tone (ok, run, bad, off) and one line of words (the PC's reason, as text). */
export function sheetRows(run) {
  return (run?.steps ?? []).map((step) => {
    const name = String(step.name ?? '');
    const reason = String(step.reason ?? '');
    if (step.state === 'RUN_STEP_STATE_DONE') return { name, tone: 'ok', note: 'Done' };
    if (step.state === 'RUN_STEP_STATE_RUNNING') return { name, tone: 'run', note: 'Running now' };
    if (step.state === 'RUN_STEP_STATE_FAILED') return { name, tone: 'bad', note: reason || 'Stopped here' };
    return { name, tone: 'off', note: reason || 'Not run' };
  });
}

// The step that cannot work is the one whose name holds the whole thing the PC's sentence names: the words between "Not ready: "
// and " is not on this PC." or " can't be brought forward on this PC." (the only two forms the PC uses for a thing). The thing is
// matched whole, without regard to upper and lower case, and starts and ends at word limits ("Notepad++" keeps its plus). Only
// one step may hold it; any other sentence marks none.
const THING = /^\s*not ready:\s*(.+?)\s+(?:is not on this pc|can't be brought forward on this pc)\.?\s*$/i;
const isWordChar = (c) => c !== undefined && /[\p{L}\p{N}]/u.test(c);
export function thingOf(sentence) {
  const m = String(sentence ?? '').match(THING);
  return m ? m[1].trim().toLowerCase() : '';
}
function holds(name, thing) {
  const text = String(name ?? '').toLowerCase();
  for (let i = text.indexOf(thing); i >= 0; i = text.indexOf(thing, i + 1)) {
    if (!isWordChar(text[i - 1]) && !isWordChar(text[i + thing.length])) return true;
  }
  return false;
}

/** The index of the one step (of `names`) whose name holds the thing the sentence names, or -1 when none or more than one does. */
export function notReadyStep(names, sentence) {
  const thing = thingOf(sentence);
  if (!thing) return -1;
  const hits = (names ?? []).map((name, i) => (holds(name, thing) ? i : -1)).filter((i) => i >= 0);
  return hits.length === 1 ? hits[0] : -1;
}

/** The sheet's rows before a run (NOT_READY, nothing ran): every step by its name; the one that cannot work red, the others "Not run". */
export function notReadyRows(names, sentence) {
  const bad = notReadyStep(names, sentence);
  return (names ?? []).map((name, i) => (i === bad
    ? { name: String(name ?? ''), tone: 'bad', note: 'Not ready' }
    : { name: String(name ?? ''), tone: 'off', note: 'Not run' }));
}

/**
 * The row of the sheet's list to bring into view, or -1 for none. While a run goes, the step that runs. When the sheet opens
 * (`opened`), a step that stopped the run or could not start (a red row) is in view, so the person sees what went wrong.
 */
export function viewRow({ state, index = 0, rows = [], opened = false } = {}) {
  if (state === 'running') return index >= 1 && index <= rows.length ? index - 1 : -1;
  if (opened && (state === 'stopped' || state === 'notready')) return rows.findIndex((r) => r.tone === 'bad');
  return -1;
}

// the soft edge of the list is 32px deep: a row that is shown where more follows stands clear of it by 36px, else by 4px
export const EDGE_PX = 36, CLEAR_PX = 4;

/**
 * The scroll position that shows a row of the list: `top` and `bottom` are the row's place in the list's content, `scrollTop` and
 * `height` the list's own, and `above` / `below` say more follows (so the soft edge is there). Returns the position to scroll to;
 * a row that is already clear of the edges keeps the position it has.
 */
export function scrollToShow({ top, bottom, scrollTop = 0, height = 0, above = false, below = false } = {}) {
  const topPad = above ? EDGE_PX : CLEAR_PX, bottomPad = below ? EDGE_PX : CLEAR_PX;
  if (top - topPad < scrollTop) return Math.max(0, top - topPad);
  if (bottom + bottomPad > scrollTop + height) return bottom + bottomPad - height;
  return scrollTop;
}

/** What the sheet offers for a view: Stop while it runs; Try step N again and Start over after a stop; Check again when nothing ran. */
export function sheetActions(view) {
  if (view.state === 'running') return [{ kind: 'stop' }];
  if (view.state === 'stopped') return [{ kind: 'from', step: view.index, words: `Try step ${view.index} again` }, { kind: 'from', step: 1, words: 'Start over' }];
  if (view.state === 'notready') return [{ kind: 'from', step: 1, words: 'Check again' }];
  return [];
}
