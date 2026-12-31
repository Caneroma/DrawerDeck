// What a tap on a waiting AI chat does on a phone or tablet, as far as the model says it: which sheet opens, who may answer,
// the words of the sheet and of "Show me on the PC", and when that button may be pressed again. Pure: no DOM. The sheet is in
// deck/chat-tap.js. Tested in web/test/deck/chat-tap-model.test.js.
import { programOf, chatViews } from './chats-model.js';
import { pendingAsks } from './answer-model.js';
import { isChatAlert } from './alert-words.js';

export const SHOW_AGAIN_MS = 5000;     // "Look at your PC" cannot be pressed again for this long
export const SHOW_FAILED_WORD = "Couldn't open it. Go to Connections on the PC.";
export const CANNOT_ANSWER_WORD = "This one can't be answered from here.";
export const ANSWER_LINE = 'Answer it on your PC.';
export const BOX_HEADING = 'Want to answer from here?';
const ANSWERING = ['Claude', 'OpenCode', 'Codex'];   // the programs whose asks a device may answer (Antigravity has none)
const COLOUR_OF = { Claude: 'coral', OpenCode: 'cyan', Codex: 'green', Antigravity: 'violet' };   // the names of the colours in the look (data-c)

/** Whether a device may answer the chats of this program at all. */
export function answersOf(program) {
  return ANSWERING.includes(programOf(program).name);
}

/**
 * Which sheet a tap on a chat opens: 'pc' (the chat does not wait: the PC page, as before), 'answer' (an ask waits and this
 * device has the right: the answer sheet), 'ask' (the device has no right: the sheet with the three steps and Show me on the
 * PC), 'plain' (the right, but no ask came, or the program cannot be answered here: Close only).
 */
export function tapCaseOf({ waits, right, asked, program }) {
  if (!waits) return 'pc';
  if (!answersOf(program)) return 'plain';
  if (right && asked) return 'answer';
  return right ? 'plain' : 'ask';
}

/**
 * Whether a chat of this program waits, from the store's parts: the chats (`chats`, the PC's ChatList), the alerts (`alerts`,
 * { alerts }) and the asks (`chatAsks`). `pcNow` is the PC's clock now. Returns { waits, title, asked }: the title of the first
 * waiting chat of the program, from the chats (the asks have none of their own here); `asked` says an ask of the program waits.
 */
export function waitingOf(s, program, pcNow) {
  const name = programOf(program).name;
  const waiting = chatViews(s.chats, { pcNow }).filter((v) => v.state === 'needs' && v.name === name);
  const alertWaits = (s.alerts?.alerts ?? []).some((a) => a.needsYou && isChatAlert(a) && programOf(a.source).name === name);
  const askWaits = pendingAsks(s.chatAsks).some((ask) => programOf(ask.source || 'Claude').name === name);
  return { waits: waiting.length > 0 || alertWaits || askWaits, title: waiting[0]?.title ?? '', asked: askWaits };
}

/** The program's name as the steps say it: "Claude Code" (the headings say "Claude"), OpenCode, Antigravity. */
export function labelOf(program) {
  const who = programOf(program);
  return who.name === 'Claude' ? 'Claude Code' : who.name;
}

/** The title of the sheet, for the screen reader and the sheet's head: the program's own name. */
export function sheetTitleOf(program) {
  return `${programOf(program).name} waits for your answer`;
}

/**
 * The three steps of the box, in order: the PC's window, the program, and the switch for this device. `device` is the name the
 * page knows ('' when it does not: "this device"); `deviceIcon` is its picture. Each row is { icon, color, segments }, and a
 * segment is [text] or [text, true] for a bold word.
 */
export function waysOf({ program, device = '', deviceIcon = 'device-mobile' }) {
  const who = programOf(program);
  return [
    { icon: 'desktop-tower', color: 'slate', segments: [['On the PC, open '], ['Connections', true]] },
    { icon: who.icon, logo: who.logo, color: COLOUR_OF[who.name] ?? 'slate', segments: [['Open '], [labelOf(program), true]] },
    { icon: deviceIcon, color: 'slate', segments: [['Switch on '], ['Can answer', true], [' beside '], [device || 'this device', true]] },
  ];
}

/**
 * The look of "Show me on the PC" and of Close, for a phase: 'idle' (or none), 'sending' (the other button dims), 'acked' (a
 * check and "Look at your PC", locked for SHOW_AGAIN_MS from ackedAt), 'failed' (back to the words, with the line).
 * `nowAt` is the page's clock now (performance.now). Returns { word, icon, locked, dimClose, line }.
 */
export function showStateOf({ phase = 'idle', ackedAt = 0, nowAt = 0 } = {}) {
  if (phase === 'sending') return { word: 'Sending…', icon: null, locked: true, dimClose: true, line: '' };
  if (phase === 'acked') {
    return { word: 'Look at your PC', icon: 'check', locked: nowAt - ackedAt < SHOW_AGAIN_MS, dimClose: false, line: '' };
  }
  return { word: 'Show me on the PC', icon: null, locked: false, dimClose: false, line: phase === 'failed' ? SHOW_FAILED_WORD : '' };
}
