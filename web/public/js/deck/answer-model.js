// The model of answering an AI chat's ask (deck/answer-sheet.js shows it): what waits, the time an ask has left on this
// device's own steady clock, whether Allow may be offered, the answer that goes out once, and the choices of a question.
// No DOM here. Tested in web/test/deck/answer-model.test.js.
import { cleanTyped } from './answer-text.js';

export const ANSWER_SHOW_MS = 1500;    // how long a result stays before the next ask slides in (or the sheet closes)
export const LOCK_MS = 600;            // the buttons are dead this long after an ask comes on the sheet
export const UNSURE_MS = 5000;         // no answer from the PC in this time: "Not sure it arrived"
export const CHOICE_TEXT_MAX = 2000;   // the most characters of "Something else"
export const OPENCODE_ANSWER_MS = 20_000;   // OpenCode reads the request again (4 s), gives the reply 8 s and looks once more: up to 16 s
export const SLOW_ANSWER_MS = 5000;         // after this long a slow answer of OpenCode says it takes a moment

/** The asks that wait: those without an ending, in the order the PC sent them. */
export function pendingAsks(list) {
  return (list?.asks ?? []).filter((ask) => ask.ended === undefined);
}

/** The outcome of each ask that has ended in the list: id -> ASK_... */
export function endedOutcomes(list) {
  const out = new Map();
  for (const ask of list?.asks ?? []) if (ask.ended !== undefined) out.set(ask.id, ask.ended.outcome);
  return out;
}

/** What an ask is about: command, file, tool, questions, or tool for anything without content (only a deny is safe then). */
export function askKind(ask) {
  if (ask.command !== undefined) return 'command';
  if (ask.file !== undefined) return 'file';
  if (ask.questions !== undefined) return 'questions';
  if (ask.tool !== undefined) return 'tool';
  if (ask.ended !== undefined) return 'ended';
  return 'tool';
}

/** The time an ask has left on this device: `left_ms` from the moment the list came (`receivedAt`), read at `nowAt`. */
export function leftMs(ask, receivedAt, nowAt) {
  const gone = Math.max(0, nowAt - receivedAt);
  return Math.max(0, Number(ask.leftMs ?? 0) - gone);
}

/** Allow is offered only for a whole command, file change or tool input: never for a question, never when the PC
 *  left something out (`deny_only`). */
export function mayAllow(ask) {
  if (ask.denyOnly === true) return false;
  return ['command', 'file', 'tool'].includes(askKind(ask));
}

/** The result a finished ask shows: the PC's ending, or this device's own answer when the PC says it answered. */
export function outcomeResult(outcome, sentKind) {
  switch (outcome) {
    case 'ASK_ALLOWED': return 'allowed';
    case 'ASK_DENIED': return 'denied';
    case 'ASK_ELSEWHERE': return 'elsewhere';
    case 'ASK_TOO_LATE': return 'late';
    case 'ASK_ANSWERED': return sentKind ?? 'answered-device';
    default: return 'late';
  }
}

/** The words and pictures of each result, as the mock-up has them (sentence case, short). */
export const RESULT_WORDS = Object.freeze({
  allowed: ['check', 'Allowed. Claude goes on.'],
  denied: ['x', 'Denied. Claude knows.'],
  sent: ['check', 'Sent. Claude goes on.'],
  elsewhere: ['desktop-tower', 'Answered on the PC.'],
  'answered-device': ['desktop-tower', 'Answered on another device.'],
  late: ['warning', 'Too late. Answer on the PC.'],
  refused: ['warning', 'Not sent. Answer on the PC.'],
  unsure: ['warning', 'Not sure it arrived. Look at your PC.'],
  away: ['warning', 'Looking for your PC. Nothing was sent.'],
});

/** The result line of a finished result with the program's name in it ("Allowed. OpenCode goes on."); the others as RESULT_WORDS. */
export function resultWordsOf(key, source) {
  const who = source || 'Claude';
  if (key === 'allowed') return ['check', `Allowed. ${who} goes on.`];
  if (key === 'denied') return ['x', `Denied. ${who} knows.`];
  if (key === 'sent') return ['check', `Sent. ${who} goes on.`];
  return RESULT_WORDS[key];
}

/** The line that says an answer did not reach the program (ASK_FAILED: the sheet stays and the buttons work again), or null. */
export function failedLineOf(source, code) {
  return code === 'ASK_FAILED' ? `That did not reach ${source || 'Claude'}. Try again, or answer on the PC.` : null;
}

/** Whether an ask has a time of its own on the device (Claude's do; OpenCode's have none, so nothing counts down for them). */
export function isTimedAsk(ask) {
  return (ask?.source || 'Claude') === 'Claude';
}

/** The rows of a question's choices, and "Something else" after them unless the ask allows choices only. */
export function choiceRows(question, { choicesOnly = false } = {}) {
  const rows = question.choices.map((choice) => ({ name: choice.name, explains: choice.explains, other: false }));
  if (!choicesOnly) rows.push({ name: 'Something else', explains: 'Type your answer', other: true });
  return rows;
}

/**
 * Sends each answer once. `send(askId, body)` resolves { ok, code }; `after(ms, fn)` runs fn later and returns a cancel.
 * Phases: sending, acked (the PC has it), unsure (no answer in five seconds: nothing is sent again), lost (the connection ended
 * while it was on its way: no result is shown, and `reconcile(list)` decides when the list is back), failed (the PC refused it,
 * with its code; ASK_FAILED lets the buttons work again). NOT_CONNECTED means nothing left the phone: the ask may be answered
 * again. `onChange(askId)` runs when a phase changes.
 */
export function createAnswerer({ send, after, onChange = () => {}, unsureMs = UNSURE_MS, now = () => performance.now() }) {
  const sent = new Map();   // askId -> { kind, phase, code, cancel, at, lostAt }
  const settle = (id, entry, patch) => {
    entry.cancel?.();
    Object.assign(entry, patch, { cancel: null });
    onChange(id);
  };
  return {
    /**
     * Sends the answer for the ask, once. Returns false when this ask was already answered (or is on its way). `source` is the
     * program: OpenCode's answers have 20 seconds, Claude's 5.
     */
    submit(askId, kind, body, { source } = {}) {
      const before = sent.get(askId);
      if (before && !(before.phase === 'failed' && before.code === 'ASK_FAILED')) return false;
      const limits = answerLimitsOf(source);
      const entry = { kind, phase: 'sending', code: null, cancel: null, at: now(), lostAt: null };
      sent.set(askId, entry);
      entry.cancel = after(source === undefined || isTimedAsk({ source }) ? unsureMs : limits.unsureMs, () => {
        if (entry.phase === 'sending') settle(askId, entry, { phase: 'unsure', code: null });
      });
      Promise.resolve(send(askId, body, { timeoutMs: limits.requestMs })).then((result) => {
        if (sent.get(askId) !== entry) return;
        if (result?.ok) {
          settle(askId, entry, { phase: 'acked', code: null });
        } else if (result?.code === 'NOT_CONNECTED') {
          entry.cancel?.();
          sent.delete(askId);
          onChange(askId);
        } else if (result?.code === 'LOST') {
          settle(askId, entry, { phase: 'lost', code: null, lostAt: now() });
        } else if (result?.code === 'TIMEOUT') {
          settle(askId, entry, { phase: 'unsure', code: null });
        } else {
          settle(askId, entry, { phase: 'failed', code: result?.code ?? 'INTERNAL' });
        }
      });
      return true;
    },
    /**
     * The list is read again: an answer that was lost and whose ask still waits may be sent again. Only a list that came
     * after the loss, while the PC is ready, may decide; one whose ask has ended keeps the list's word.
     */
    reconcile(list, { readyNow = false, listAt = 0 } = {}) {
      if (!readyNow) return;
      const waiting = new Set(pendingAsks(list).map((ask) => ask.id));
      for (const [id, entry] of sent) {
        if (entry.phase === 'lost' && listAt > entry.lostAt && waiting.has(id)) { sent.delete(id); onChange(id); }
      }
    },
    /** When the answer was sent, and when the connection ended while it was on its way (null for none). */
    sentAt: (askId) => sent.get(askId)?.at ?? null,
    lostAt: (askId) => sent.get(askId)?.lostAt ?? null,
    /** { phase, kind, code } of an answer, or undefined when none was sent (or it was never sent). */
    state(askId) {
      const entry = sent.get(askId);
      return entry ? { phase: entry.phase, kind: entry.kind, code: entry.code } : undefined;
    },
  };
}

/** The time limits of an answer: the unsure wait, and the request's own (undefined keeps the connection's, 15 s). */
export function answerLimitsOf(source) {
  if (source === undefined || isTimedAsk({ source })) return { unsureMs: UNSURE_MS, requestMs: undefined };
  return { unsureMs: OPENCODE_ANSWER_MS, requestMs: OPENCODE_ANSWER_MS };
}

/**
 * The result key an ask shows. `ending` is the list's outcome for it (or undefined), `state` the answer sent (or undefined),
 * `waiting` whether the list still has the ask, `listFresh` whether a list came after the loss of the answer's link, `sentKind`
 * the answer's kind. A lost answer shows nothing until a fresh list decides; no state and no ask shows 'late'.
 */
export function answerKeyOf({ ending, state, waiting = false, listFresh = false, sentKind = null } = {}) {
  if (ending !== undefined) return outcomeResult(ending, sentKind ?? state?.kind ?? null);
  if (state?.phase === 'lost') {
    if (!listFresh || waiting) return null;
    return 'late';
  }
  if (state) return answerResult(state);
  return waiting ? null : 'late';
}

/** The line under the sheet while a slow answer of a program with a time of its own (OpenCode) is still on its way. */
export function slowLineOf({ state, source, sentAt, nowAt }) {
  if (state?.phase !== 'sending' || isTimedAsk({ source })) return null;
  return nowAt - (sentAt ?? nowAt) >= SLOW_ANSWER_MS ? `${source} takes a moment.` : null;
}

/** The word and the dimming of a button of the sheet: 'Sending…' on the pressed one while its answer is on its way; the others are dimmed. */
export function buttonWordOf(button, state, idle) {
  const sending = state?.phase === 'sending';
  return { word: sending && state.kind === button ? 'Sending…' : idle, dim: sending && state.kind !== button };
}

/** The result key of an answer's state, for RESULT_WORDS; null while it is still on its way. */
export function answerResult(state) {
  if (!state) return null;
  if (state.phase === 'acked') return state.kind;
  if (state.phase === 'unsure') return 'unsure';
  if (state.phase === 'failed') return state.code === 'ASK_FAILED' ? null : state.code === 'ASK_GONE' ? 'late' : 'refused';
  return null;
}

/**
 * The line while the PC is away: "Nothing was sent" only when no answer left the phone. An answer that was on its way (sending,
 * or lost when the connection ended) may have reached the PC, so the line says only that the PC is being looked for.
 */
export function awayLineOf(state) {
  if (state?.phase === 'sending' || state?.phase === 'lost') return 'Looking for your PC.';
  return 'Looking for your PC. Nothing was sent.';
}

// ---- questions with choices ----

const other = (question) => question.choices.length;   // the index that stands for "Something else"

/** A question's state: the chosen indexes (a Set; the index of Something else is `choices.length`) and the typed text. */
export function emptyChoice() {
  return { sel: new Set(), text: '' };
}

/** One tap: with one choice it replaces the chosen one; with several it toggles it. Returns a new state. */
export function pickChoice(question, state, index) {
  if (question.several) {
    const sel = new Set(state.sel);
    if (sel.has(index)) sel.delete(index); else sel.add(index);
    return { ...state, sel };
  }
  return { ...state, sel: new Set([index]) };
}

/** Ready to go on or send: something is chosen, and Something else has its text. */
export function choiceReady(question, state) {
  if (state.sel.size === 0) return false;
  if (!state.sel.has(other(question))) return true;
  return cleanTyped(state.text).trim() !== '';
}

/** The answer of one question: the chosen indexes in order, and the own text only when Something else is chosen. */
export function choiceAnswer(question, state) {
  const chosen = [...state.sel].filter((i) => i < other(question)).sort((a, b) => a - b);
  const ownText = state.sel.has(other(question)) ? cleanTyped(state.text).trim().slice(0, CHOICE_TEXT_MAX) : '';
  return { chosen, ownText };
}

/** The answers of all questions in order, or null while one of them is not ready. */
export function choiceAnswers(questions, states) {
  if (!questions.every((q, i) => choiceReady(q, states[i]))) return null;
  return questions.map((q, i) => choiceAnswer(q, states[i]));
}

// ---- what a file change and an ask say ----

/** How a line of a file change is drawn: the sign and the ground (del on red, add on green, same plain). */
export function lineShape(kind) {
  if (kind === 'FILE_LINE_GONE') return { sign: '-', cls: 'del' };
  if (kind === 'FILE_LINE_NEW') return { sign: '+', cls: 'add' };
  return { sign: ' ', cls: 'same' };
}

/** The headline of an ask: what the program wants, in its own words. */
export function askTitle(ask) {
  const source = ask.source || 'Claude';
  switch (askKind(ask)) {
    case 'command': return `${source} wants to run a command`;
    case 'file': return `${source} wants to change a file`;
    case 'questions': return `${source} asks`;
    case 'tool': return ask.tool?.tool ? `${source} wants to use ${ask.tool.tool}` : `${source} wants to use a tool`;
    default: return `${source} wants to use a tool`;
  }
}

// ---- the words of an ask on the sheet ----

/** Whether the ask still waits in the list: it is there and has not ended. Nothing is sent for an ask that does not. */
export function stillWaits(list, id) {
  return pendingAsks(list).some((ask) => ask.id === id) && !endedOutcomes(list).has(id);
}

/** The name of the sheet for screen readers: the program, waiting for an answer. */
export function sheetName(ask) {
  return `${ask.source || 'Claude'} waits for your answer`;
}

/** The chat's line under the headline: "Title, in project"; only "In project" when the title is empty; nothing when neither. */
export function chatLineOf(ask) {
  const title = ask.title ?? '';
  const project = ask.project ?? '';
  if (title && project) return `${title}, in ${project}`;
  if (project) return `In ${project}`;
  return title;
}

/** The note the PC gives a file change ("Writes the whole file."), or '' when it gives none. */
export function fileNoteOf(ask) {
  return ask.file?.note ?? '';
}

/** What stays on the sheet once an ask has a result: the ask itself (the command or change, what Claude says; a question only
 *  its question). The buttons, the hint and the quiet line go; the result stands in their place. */
export const KEPT_WHEN_DONE = Object.freeze({
  command: Object.freeze(['box', 'says']),
  file: Object.freeze(['file', 'note', 'box']),
  tool: Object.freeze(['box']),
  questions: Object.freeze(['question']),
});

export const RETURN_WAIT_MS = 5000;   // after the link is back, the list may take this long before the sheet gives up

/**
 * What a sheet does with no list while an answer was on its way (sending, or lost when the link ended). 'wait': it stays, "Looking
 * for your PC.", until the first list after the return; 'decide': a list that came after the loss, with the link back, decides
 * (its result, the ask again, or "Too late"); 'close': the link is back and no list came within RETURN_WAIT_MS; 'none': no answer
 * is on its way, so the sheet closes as before. `readySince` is when the link was ready again (null while it is not).
 */
export function answerWaitOf({ phase, lostAt = null, readySince = null, ready = false, list = null, listAt = 0, nowAt = 0 } = {}) {
  if (phase !== 'sending' && phase !== 'lost') return 'none';
  if (ready && list && listAt > (lostAt ?? Infinity)) return 'decide';
  if (ready && readySince !== null && nowAt - readySince >= RETURN_WAIT_MS) return 'close';
  return 'wait';
}
