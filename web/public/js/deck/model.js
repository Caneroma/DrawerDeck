// The Deck's rules without a screen: pages of buttons, colours, pictures, why a run failed, and how
// a press looks over time. Pure: tested in web/test/deck/model.test.js.

import { macroSections } from '../pages/macros-sections.js';
import { classifySensor, primaryTemperatureIndex } from '../pages/system-model.js';

const RUNNING_AFTER_MS = 250;   // a press shows running only after this long, so a quick one shows sent
const SENT_MS = 900;
const DONE_MS = 1600;
const LATE_MS = 2000;           // a run this old when first seen was not started just now: its time counts from the PC's start
const TIMED_OUT = 'MACRO_RUN_STATE_TIMED_OUT';
const SUCCEEDED = 'MACRO_RUN_STATE_SUCCEEDED';
const FINAL = new Set([SUCCEEDED, 'MACRO_RUN_STATE_FAILED', TIMED_OUT]);
const UNGROUPED = 'Buttons';
/** What the list of the sets of buttons is called: each set is a deck ("page" is Deck, Music, Touchpad and PC). */
export const LIST_WORDS = Object.freeze({ title: 'Decks', all: 'All decks' });
const READY = Object.freeze({ state: 'ready', seconds: 0, word: '' });
const LIMIT = 200;              // ended runs kept for events(); the oldest go first

/** The pages of the Deck: [{ name, macros }]. Buttons without a group come first, named Buttons. */
export function pagesOf(catalog) {
  const macros = catalog?.macros ?? [];
  if (macros.length === 0) return [];
  return macroSections(macros).map((section) => ({
    name: section.group === '' ? UNGROUPED : section.group,
    macros: section.macros,
  }));
}

// The seven colours a macro is stored as (the bright values), and the older colours with the name they show as.
const FIXED_COLOURS = {
  '#FF7A66': 'coral', '#FFBE55': 'amber', '#4FD69A': 'green', '#52CDEB': 'cyan', '#74A8FF': 'blue',
  '#AC93FF': 'violet', '#D5DDEE': 'slate',
  '#DAFA9C': 'green', '#5EEAD4': 'cyan', '#60A5FA': 'blue', '#FBBF24': 'amber',
  '#F87171': 'coral', '#C4B5FD': 'violet', '#F9A8D4': 'coral', '#A3A599': 'slate',
};
const HUES = [[8, 'coral'], [38, 'amber'], [154, 'green'], [192, 'cyan'], [218, 'blue'], [253, 'violet']];

function rgbOf(hex) {
  const match = /^#([0-9A-F]{6}|[0-9A-F]{3})$/.exec(hex);
  if (!match) return null;
  const digits = match[1].length === 3 ? [...match[1]].map((c) => c + c).join('') : match[1];
  return [0, 2, 4].map((i) => parseInt(digits.slice(i, i + 2), 16));
}

/** The key colour for a macro colour: one of seven, the nearest by hue; greys and non-colours are slate. */
export function nearestColour(hex) {
  const key = String(hex ?? '').trim().toUpperCase();
  if (FIXED_COLOURS[key]) return FIXED_COLOURS[key];
  const rgb = rgbOf(key);
  if (!rgb) return 'slate';
  const [r, g, b] = rgb.map((v) => v / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  const d = max - min, l = (max + min) / 2;
  const saturation = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  if (saturation < 0.2) return 'slate';
  let hue;
  if (max === r) hue = ((g - b) / d) % 6;
  else if (max === g) hue = (b - r) / d + 2;
  else hue = (r - g) / d + 4;
  const degrees = (hue * 60 + 360) % 360;
  let best = 'slate', bestDistance = Infinity;
  for (const [at, name] of HUES) {
    const distance = Math.min(Math.abs(degrees - at), 360 - Math.abs(degrees - at));
    if (distance < bestDistance) { bestDistance = distance; best = name; }
  }
  return best;
}

// The symbols a macro can carry, and the picture for each. A symbol is matched by its text.
const PICTURES = [
  ['▶▸', 'play'], ['◀«', 'skip-back'], ['»', 'skip-forward'], ['+', 'speaker-high'], ['−', 'speaker-low'],
  ['×', 'speaker-slash'], ['●◉○', 'record'], ['■', 'stop-circle'], ['▲↑⬆⇧^', 'arrow-up'], ['▼↓⬇', 'arrow-down'],
  ['⇥', 'arrow-right'], ['↵', 'check'], ['↻', 'arrow-clockwise'], ['>_', 'terminal-window'], ['@', 'globe'],
  ['/|', 'code'], ['▤', 'folder'], ['▣', 'app-window'], ['?', 'lightbulb'], ['!', 'bell'], ['$', 'lightning'],
  ['%', 'flask'], ['#&=', 'stack'], ['~', 'broom'],
];

const PICTURE_NAME = /^:[a-z0-9-]{1,30}$/;

/**
 * The picture name for a macro. `:` and a name show that picture (look/pictures.js asks the PC for it). A symbol
 * the table does not match is a globe when the macro has a site icon, and a star otherwise.
 */
export function pictureFor(macro) {
  const symbol = String(macro?.icon ?? '').trim();
  if (PICTURE_NAME.test(symbol)) {
    const name = symbol.slice(1);
    return name;   // any name: the PC has the picture, or a star when it has none
  }
  const hit = symbol ? PICTURES.find(([chars]) => chars.includes(symbol)) : null;
  if (hit) return hit[1];
  return macro?.iconHash ? 'globe' : 'star';
}

/** The words a failed run shows. The PC's own error text is never shown. */
// Why a press failed, by the PC's fault (RunFault in deck.proto): the key's word, the line over the deck, the sheet's text and what
// to do on the PC. `{name}` is the button, `{needs}` what a script needs, `{exit_code}` the fault number. Pure.
const FAILED = 'MACRO_RUN_STATE_FAILED';
const FAULT_NAMES = ['UNSPECIFIED', 'FILE_GONE', 'NO_PROGRAM', 'NO_INTERPRETER', 'FOLDER_GONE', 'NOT_ALLOWED', 'ENDED_BADLY'];
const FAULTS = {
  TIMED_OUT: { did: 'did not finish', word: 'Took too long', line: 'It took too long.', text: 'It ran longer than its time limit, so it was stopped.', todo: 'Give it more time on the PC: Your Decks, {name}.' },
  FILE_GONE: { did: 'did not open', word: 'Not found', line: 'The file is not where it was.', text: 'The file it opens is not where it was. Somebody moved it, renamed it or deleted it.', todo: 'On the PC, choose the file again: Your Decks, {name}, Change.' },
  NO_PROGRAM: { did: 'did not open', word: 'Not installed', line: 'The program is not on the PC.', text: 'The program it opens is not on this PC any more.', todo: 'Install it again, or choose another one on the PC: Your Decks, {name}, Change.' },
  NO_INTERPRETER: { did: 'did not open', word: 'Needs {needs}', line: '{needs} is not on the PC.', text: 'This script needs {needs}, and {needs} is not on this PC.', todo: 'Install {needs} on the PC, then press again.' },
  FOLDER_GONE: { did: 'did not open', word: 'No folder', line: 'Its folder is not where it was.', text: 'The folder it starts in is not there any more.', todo: 'On the PC, choose the folder again: Your Decks, {name}, Change.' },
  NOT_ALLOWED: { did: 'did not open', word: 'Not allowed', line: 'The PC did not let it start.', text: 'This PC does not let DrawerDeck start it.', todo: 'Try it on the PC with a double click. If it asks for an administrator, a button cannot start it.' },
  ENDED_BADLY: { did: 'did not finish', word: 'Failed', line: 'It stopped with a fault.', text: 'It started and then stopped with fault {exit_code}.', plain: 'It started and then stopped with a fault.', todo: 'Look at it on the PC: Your Decks, {name}, Try it.' },
};

/** The words of a failed run with its fault or a timeout; null for a run without one (failWords keeps its words then). */
export function faultOf(run) {
  if (run?.state === TIMED_OUT) return wordsOf(FAULTS.TIMED_OUT, run);
  if (run?.state !== FAILED) return null;
  const code = typeof run.fault === 'number' ? FAULT_NAMES[run.fault] : String(run.fault ?? '').replace(/^RUN_FAULT_/, '');
  return FAULTS[code] ? wordsOf(FAULTS[code], run) : null;
}
function wordsOf(entry, run) {
  const fill = (text) => text.replaceAll('{name}', run.macroLabel || 'this button').replaceAll('{needs}', run.needs || 'a script program')
    .replaceAll('{exit_code}', String(run.exitCode ?? ''));
  const text = entry.plain && run.exitCode == null ? entry.plain : entry.text;   // a run that stopped without a code
  return { did: entry.did, word: fill(entry.word), line: fill(entry.line), text: fill(text), todo: fill(entry.todo) };
}

/** The key's word for a failed run: its fault's word, else the words it always had (by its error). */
export function failWords(run) {
  const fault = faultOf(run);
  if (fault) return fault.word;
  if (run?.state === TIMED_OUT) return 'Took too long';
  const error = String(run?.error ?? '');
  if (error.includes('Interpreter not found') || error.includes('No such file') || error.includes('program not found')) {
    return 'Not installed';
  }
  if (error.startsWith('failed to start')) return 'Cannot run it';
  return 'Failed';
}

/**
 * What the PC's answer to a press means for the button (deck.js runMacro): 'started' when the PC accepted it (its run shows when
 * the list has it: an accepted press is never a failure), 'notready' for NOT_READY (its sentence is kept), 'busy' for a refusal
 * because the button already runs (another device: no failure), 'failed' for any other refusal. `holds` is whether the run memory
 * still holds the button's run.
 */
export function pressAnswer(result, holds) {
  if (result?.ok) return 'started';
  if (result?.code === 'NOT_READY') return 'notready';
  return holds ? 'busy' : 'failed';
}

/**
 * Remembers what the PC's runs did, as this page saw them. One lives as long as the page. Times are
 * this device's clock: when a change was first seen here. The PC's clock only says how long a run had
 * already been going when this page first saw it.
 */
export function createRunMemory() {
  let primed = false;
  const seen = new Map();     // runId -> { macroId, firstSeen, endedAt, ok, words, old }
  const current = new Map();  // macroId -> the record that shows on its button
  const mine = new Set();     // runIds this device started
  const sending = new Set();  // macroIds whose press the PC has not answered
  const ended = new Map();    // runId -> { macroId, ok, announced }

  const finished = (run) => FINAL.has(run.state);

  // `pcNow` is the PC's clock now, when it is known. `known` is the ids of the buttons this page has: a run
  // of any other button (a try of a button not stored yet) is not kept and shows nowhere.
  function update(runs, now, pcNow, known) {
    const list = [...(runs ?? [])]
      .filter((run) => !known || known.has(run.macroId))
      .sort((a, b) => (a.startedAtMs ?? 0) - (b.startedAtMs ?? 0));
    for (const run of list) {
      let rec = seen.get(run.runId);
      if (!rec) {
        // a run already finished when the page starts to look (first, or after a rest) is old: nothing shows for it,
        // and it ends what an earlier run of the button still showed. Not so for a run this device started.
        if (!primed && finished(run) && !mine.has(run.runId)) {
          seen.set(run.runId, { macroId: run.macroId, old: true });
          if (current.get(run.macroId)?.endedAt != null) current.delete(run.macroId);
          continue;
        }
        const age = pcNow > 0 && run.startedAtMs > 0 && !finished(run) ? pcNow - run.startedAtMs : 0;
        rec = { macroId: run.macroId, firstSeen: age > LATE_MS ? now - age : now, endedAt: null, ok: false, words: '', old: false, failedAtMs: 0 };
        seen.set(run.runId, rec);
        current.set(run.macroId, rec);
      }
      if (rec.old || rec.endedAt !== null || !finished(run)) continue;
      rec.endedAt = now;
      rec.ok = run.state === SUCCEEDED;
      rec.stopped = run.stopped === true;   // a person ended it: that is no failure
      const failed = !rec.ok && !rec.stopped;
      rec.words = failed ? failWords(run) : '';
      rec.fault = failed ? faultOf(run) : null;   // its line and sheet, when the fault is known
      rec.failedAtMs = failed ? run.finishedAtMs ?? 0 : 0;   // by the PC's clock, to know what it said later
      // a stop vibrates under the finger that asked for it, so it is not told again
      ended.set(run.runId, { macroId: run.macroId, ok: rec.ok, announced: rec.stopped });
      if (ended.size > LIMIT) ended.delete(ended.keys().next().value);
    }
    primed = true;
    const present = new Set(list.map((run) => run.runId));
    for (const [id, rec] of seen) {
      if (present.has(id)) continue;
      seen.delete(id);
      // the PC program started again: it will never say how this run ended
      if (rec.endedAt === null && current.get(rec.macroId) === rec) current.delete(rec.macroId);
    }
  }

  // the page stops looking; what it knows stays, and the next list is read as after a pause
  function rest() { primed = false; }

  function look(macroId, now) {
    const rec = current.get(macroId);
    if (!rec) return { ...READY };
    if (rec.endedAt === null) {
      const elapsed = now - rec.firstSeen;
      if (elapsed < RUNNING_AFTER_MS) return { ...READY };
      // whole seconds of the clock, so that every time beside Running moves on at the same moment
      return { state: 'running', seconds: Math.floor(now / 1000) - Math.floor(rec.firstSeen / 1000), word: '' };
    }
    const sinceEnd = now - rec.endedAt;
    if (rec.stopped) return sinceEnd < DONE_MS ? { state: 'stopped', seconds: 0, word: 'Stopped' } : { ...READY };
    if (!rec.ok) return { state: 'failed', seconds: 0, word: rec.words };
    if (rec.endedAt - rec.firstSeen >= RUNNING_AFTER_MS) {
      return sinceEnd < DONE_MS ? { state: 'done', seconds: 0, word: 'Done' } : { ...READY };
    }
    return sinceEnd < SENT_MS ? { state: 'sent', seconds: 0, word: '' } : { ...READY };
  }

  /** When the failed run that shows on the button ended, by the PC's clock; 0 when none does. */
  function failedAt(macroId) { return current.get(macroId)?.failedAtMs ?? 0; }

  // no second press while one is on its way, or while the button's run has not ended
  function holds(macroId) {
    const rec = current.get(macroId);
    return sending.has(macroId) || (rec !== undefined && rec.endedAt === null);
  }

  // the PC listed a run of the button that has not ended
  function going(macroId) {
    const rec = current.get(macroId);
    return rec !== undefined && rec.endedAt === null;
  }

  function answered(macroId) { sending.delete(macroId); }

  function pressed(macroId) {
    sending.add(macroId);
    const rec = current.get(macroId);
    if (rec && rec.endedAt !== null && !rec.ok) current.delete(macroId);
  }

  function refused(macroId, words) {
    current.set(macroId, { macroId, firstSeen: 0, endedAt: 0, ok: false, words, old: false });
  }

  function next(now) {
    let soonest = null;
    const at = (ms) => { if (ms > 0 && (soonest === null || ms < soonest)) soonest = ms; };
    for (const rec of current.values()) {
      if (rec.endedAt === null) {
        const elapsed = now - rec.firstSeen;
        if (elapsed < RUNNING_AFTER_MS) at(RUNNING_AFTER_MS - elapsed);
        else at(1000 - (now % 1000));   // one wake a second, however many programs are open
      } else if (rec.ok || rec.stopped) {
        const window = rec.stopped || rec.endedAt - rec.firstSeen >= RUNNING_AFTER_MS ? DONE_MS : SENT_MS;
        at(window - (now - rec.endedAt));
      }
    }
    return soonest;
  }

  function started(runId) { mine.add(runId); }

  // the failures of presses this device made, each told once: { macroId, fault } (deck.js shows the line over the deck)
  function takeFailures() {
    const out = [];
    for (const [runId, rec] of seen) {
      if (!rec.fault || rec.told || !mine.has(runId)) continue;
      rec.told = true;
      out.push({ macroId: rec.macroId, fault: rec.fault });
    }
    return out;
  }

  // the PC said yes to something that has no run (sleep, restart, turn off): it shows as a quick run that worked
  function sent(macroId, now) {
    current.set(macroId, { macroId, firstSeen: now, endedAt: now, ok: true, words: '', old: false });
  }

  function events() {
    const out = [];
    for (const [id, item] of ended) {
      if (item.announced || !mine.has(id)) continue;
      item.announced = true;
      out.push({ macroId: item.macroId, ok: item.ok });
    }
    return out;
  }

  return { update, rest, look, failedAt, holds, going, pressed, answered, refused, sent, next, started, events, takeFailures };
}

export function clockText(seconds) {
  const s = Math.max(0, Math.floor(seconds)), m = Math.floor(s / 60) % 60, p = (n) => String(n).padStart(2, '0');
  return s >= 3600 ? `${Math.floor(s / 3600)}:${p(m)}:${p(s % 60)}` : `${m}:${p(s % 60)}`;
}

/** What a key shows for a look of the run memory. `base` is the key at rest without its picture, `icon` its own picture. */
export function keyView(base, look, icon) {
  if (look.state === 'sent') return { ...base, state: 'sent', icon: 'check-circle', say: 'Sent' };
  if (look.state === 'running') return { ...base, state: 'running', lamp: true, icon, time: clockText(look.seconds) };
  if (look.state === 'done') return { ...base, state: 'done', lamp: true, icon: 'check-circle', word: 'Done', say: 'Done' };
  if (look.state === 'failed') return { ...base, state: 'failed', lamp: true, icon: 'warning', word: look.word, say: look.word };
  if (look.state === 'stopped') return { ...base, state: 'ready', icon, word: look.word, say: look.word };
  return { ...base, state: 'ready', icon };
}

const clampPercent = (v) => Math.min(100, Math.max(0, Math.round(v)));
const dash = (label) => ({ label, text: '–', percent: 0, ai: false });

/**
 * The readings strip, up to three: Processor, Graphics and Memory. `layoutIds` are the pages the PC allows; they need
 * `system`. Before the first numbers the labels show a dash. Graphics falls back to the graphics temperature, and is left
 * out with neither. The AI limits are cells of their own (deck/row.js).
 */
export function readingsOf(system, layoutIds) {
  const out = [];
  if (layoutIds.includes('system')) {
    if (!system) {
      out.push(dash('Processor'), dash('Graphics'), dash('Memory'));
    } else {
      const cpu = Number.isFinite(system.cpuUsagePercent) ? clampPercent(system.cpuUsagePercent) : null;
      out.push(cpu === null ? dash('Processor') : { label: 'Processor', text: `${cpu}%`, percent: cpu, ai: false });
      if (Number.isFinite(system.gpuUsagePercent)) {
        const gpu = clampPercent(system.gpuUsagePercent);
        out.push({ label: 'Graphics', text: `${gpu}%`, percent: gpu, ai: false });
      } else {
        // the same sensor the Monitor card picks; the degrees are shown whole, and the meter takes them as percent
        const sensors = Array.isArray(system.sensors) ? system.sensors : [];
        const at = primaryTemperatureIndex('GPU', sensors, sensors.map(classifySensor));
        if (at !== null && at !== undefined) {
          const degrees = Math.round(sensors[at].value);
          out.push({ label: 'Graphics', text: `${degrees} °C`, percent: clampPercent(degrees), ai: false });
        }
      }
      const total = system.memoryTotalBytes;
      if (Number.isFinite(system.memoryUsedBytes) && total > 0) {
        const mem = clampPercent((system.memoryUsedBytes / total) * 100);
        out.push({ label: 'Memory', text: `${mem}%`, percent: mem, ai: false });
      } else {
        out.push(dash('Memory'));
      }
    }
  }
  return out;
}

/** The meter's colour: '' for none, 'warn' or 'bad'. Readings warn from 90; AI limits have no warn step and are bad from 90. */
export function gauge(percent, ai) {
  if (ai) return percent >= 90 ? 'bad' : '';
  return percent >= 90 ? 'warn' : '';
}

/**
 * What a tap on a button does: 'hint' (a running script that can be stopped says how: "Hold to stop"), 'none' (a button
 * that is running or waiting for the PC), or 'send'. A switch is always sent: its press is the other side, and its
 * script for on may still be running.
 */
export function pressPlan({ isSwitch, stoppable, going, holds }) {
  if (isSwitch) return 'send';
  if (stoppable && going) return 'hint';
  if (holds) return 'none';
  return 'send';
}
