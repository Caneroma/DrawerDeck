// What a tap on a waiting AI chat does on a phone or tablet, as far as the model says it: which sheet opens, who may answer,
// the words of the sheet and of "Show me on the PC", and when that button may be pressed again. Pure; the sheet is in
// deck/chat-tap.js. Tested in web/test/deck/chat-tap-model.test.js.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  answersOf, tapCaseOf, waitingOf, showStateOf, waysOf, sheetTitleOf, SHOW_AGAIN_MS, SHOW_FAILED_WORD, CANNOT_ANSWER_WORD,
} from '../../public/js/deck/chat-tap-model.js';

const NOW = 1_000_000;
const chat = (id, program, state, title = 'Fix the login page') => ({ id, program, title, state, sinceMs: NOW - 60_000 });
const chats = (...list) => ({ chats: list });
const ask = (id, source = 'Claude Code') => ({ id, source, sinceMs: NOW - 5000, title: 'Fix the login page' });
const alert = (source, needsYou = true) => ({ id: 3, source, what: 'waits', name: '', needsYou, sinceMs: NOW - 1000 });

test('Claude Code and OpenCode can be answered from a device; Antigravity cannot', () => {
  assert.equal(answersOf('Claude Code'), true);
  assert.equal(answersOf('claude'), true);
  assert.equal(answersOf('OpenCode'), true);
  assert.equal(answersOf('Antigravity'), false);
  assert.equal(answersOf('Some other program'), false);
});

test('a tap on a chat that does not wait goes to the PC page, as before', () => {
  assert.equal(tapCaseOf({ waits: false, right: true, asked: false, program: 'Claude Code' }), 'pc');
  assert.equal(tapCaseOf({ waits: false, right: false, asked: false, program: 'OpenCode' }), 'pc');
});

test('a waiting chat with an ask and the right opens the answer sheet', () => {
  assert.equal(tapCaseOf({ waits: true, right: true, asked: true, program: 'Claude Code' }), 'answer');
});

test('a waiting chat and no right to answer opens the sheet with the three steps (the box)', () => {
  assert.equal(tapCaseOf({ waits: true, right: false, asked: false, program: 'Claude Code' }), 'ask');
  assert.equal(tapCaseOf({ waits: true, right: false, asked: false, program: 'OpenCode' }), 'ask');
});

test('the right but no ask came opens the plain sheet: Close only', () => {
  assert.equal(tapCaseOf({ waits: true, right: true, asked: false, program: 'Claude Code' }), 'plain');
});

test('Antigravity waits and cannot be answered here: always the plain sheet, with or without the right', () => {
  assert.equal(tapCaseOf({ waits: true, right: false, asked: false, program: 'Antigravity' }), 'plain');
  assert.equal(tapCaseOf({ waits: true, right: true, asked: false, program: 'Antigravity' }), 'plain');
});

test('a chat waits when the chats say so, with its title; an alert or an ask of the same program count too', () => {
  const s = { chats: chats(chat(1, 'Claude Code', 'CHAT_STATE_NEEDS_YOU')), alerts: null, chatAsks: null };
  assert.deepEqual(waitingOf(s, 'Claude', NOW), { waits: true, title: 'Fix the login page', asked: false });
  const alertOnly = { chats: null, alerts: { alerts: [alert('Claude Code')] }, chatAsks: null };
  assert.equal(waitingOf(alertOnly, 'Claude', NOW).waits, true);
  const askOnly = { chats: null, alerts: null, chatAsks: { asks: [ask(7)] } };
  assert.deepEqual(waitingOf(askOnly, 'Claude', NOW), { waits: true, title: '', asked: true });
});

test('a working chat, or a waiting one of another program, does not count', () => {
  const working = { chats: chats(chat(1, 'Claude Code', 'CHAT_STATE_WORKING')), alerts: { alerts: [alert('Claude Code', false)] }, chatAsks: null };
  assert.equal(waitingOf(working, 'Claude', NOW).waits, false);
  const other = { chats: chats(chat(2, 'OpenCode', 'CHAT_STATE_NEEDS_YOU')), alerts: { alerts: [alert('OpenCode')] }, chatAsks: null };
  assert.equal(waitingOf(other, 'Claude', NOW).waits, false);
});

test('the sheet is titled with the program\'s own name, waiting for an answer', () => {
  assert.equal(sheetTitleOf('Claude Code'), 'Claude waits for your answer');
  assert.equal(sheetTitleOf('OpenCode'), 'OpenCode waits for your answer');
  assert.equal(sheetTitleOf('Antigravity'), 'Antigravity waits for your answer');
});

test('the words of the steps: the device is named when the page knows its name, "this device" when not', () => {
  const rows = waysOf({ program: 'Claude Code', device: 'Pixel 9', deviceIcon: 'device-mobile' });
  assert.equal(rows.length, 3);
  assert.deepEqual(rows[0].segments, [['On the PC, open '], ['Connections', true]]);
  assert.deepEqual(rows[1].segments, [['Open '], ['Claude Code', true]]);
  assert.deepEqual(rows[2].segments, [['Switch on '], ['Can answer', true], [' beside '], ['Pixel 9', true]]);
  assert.equal(rows[2].icon, 'device-mobile');
  assert.equal(rows[1].color, 'coral', 'the program keeps its colour: coral for Claude Code');
  assert.equal(waysOf({ program: 'OpenCode', device: '' })[1].color, 'cyan');
  assert.equal(waysOf({ program: 'Antigravity', device: '' })[1].color, 'violet');
  const unnamed = waysOf({ program: 'OpenCode', device: '', deviceIcon: 'device-tablet' });
  assert.deepEqual(unnamed[1].segments, [['Open '], ['OpenCode', true]]);
  assert.deepEqual(unnamed[2].segments, [['Switch on '], ['Can answer', true], [' beside '], ['this device', true]]);
});

test('the lines of the sheet are the words of the paper', () => {
  assert.equal(SHOW_FAILED_WORD, "Couldn't open it. Go to Connections on the PC.");
  assert.equal(CANNOT_ANSWER_WORD, "This one can't be answered from here.");
});

test('Show me on the PC: idle, then sending (the other button dims), then a check that waits five seconds', () => {
  assert.deepEqual(showStateOf({ phase: 'idle' }), { word: 'Show me on the PC', icon: null, locked: false, dimClose: false, line: '' });
  assert.deepEqual(showStateOf({ phase: 'sending' }), { word: 'Sending…', icon: null, locked: true, dimClose: true, line: '' });
  const acked = { phase: 'acked', ackedAt: NOW };
  assert.deepEqual(showStateOf({ ...acked, nowAt: NOW + 1000 }), { word: 'Look at your PC', icon: 'check', locked: true, dimClose: false, line: '' });
  assert.equal(showStateOf({ ...acked, nowAt: NOW + SHOW_AGAIN_MS }).locked, false);
});

test('a failed "Show me" says why in a line and can be pressed again', () => {
  assert.deepEqual(showStateOf({ phase: 'failed' }), { word: 'Show me on the PC', icon: null, locked: false, dimClose: false, line: SHOW_FAILED_WORD });
});

test('the right that comes while the steps sheet is open, with an ask waiting, makes it the answer sheet; the lost right makes the steps again', () => {
  assert.equal(tapCaseOf({ waits: true, right: false, asked: true, program: 'Claude Code' }), 'ask', 'an ask cannot wait without the right: the steps');
  assert.equal(tapCaseOf({ waits: true, right: true, asked: true, program: 'Claude Code' }), 'answer');
  assert.equal(tapCaseOf({ waits: true, right: false, asked: false, program: 'Claude Code' }), 'ask');
});

test('the sheet closes by itself once no chat of the program waits', () => {
  const done = { chats: chats(chat(1, 'Claude Code', 'CHAT_STATE_DONE')), alerts: { alerts: [] }, chatAsks: { asks: [{ id: 1, source: 'Claude Code', ended: { outcome: 'ASK_ALLOWED' } }] } };
  assert.equal(waitingOf(done, 'Claude Code', NOW).waits, false);
});

test('an ask of Codex in the row opens the answer sheet, as Claude and OpenCode do', async () => {
  assert.equal(answersOf('Codex'), true);
  assert.equal(tapCaseOf({ waits: true, right: true, asked: true, program: 'Codex' }), 'answer');
  const { waitingOf: waiting } = await import('../../public/js/deck/chat-tap-model.js');
  const s = { chats: [], alerts: { alerts: [] }, chatAsks: { asks: [{ id: 'c1', source: 'Codex' }] } };
  assert.deepEqual(waiting(s, 'Codex', 1_800_000_000_000), { waits: true, title: '', asked: true });
});
