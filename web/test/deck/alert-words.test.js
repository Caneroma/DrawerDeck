// The alerts a phone shows: one line of words per alert (who and what, then the name), the time beside it, the split of
// what waits from the rest, and the calm clock's two lines. Pure: no DOM. The screen is in deck/alert-key.js.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { alertWords, alertWordsShort, alertTime, alertsSplit, calmAlertLines, isChatAlert, alertLook, shownAlerts, isApprovalAlert, isDiscordAlert } from '../../public/js/deck/alert-words.js';

const PC = 1_800_000_000_000;
const MIN = 60_000, HOUR = 3_600_000, DAY = 86_400_000;
const alert = (id, source, what, name = '', needs = what === 'waits', since = PC - 4 * MIN) =>
  ({ id, source, what, name, needsYou: needs, sinceMs: since });

test('one line for each matter: who, what, and the name of a chat after a colon', () => {
  assert.equal(alertWords(alert(1, 'Claude Code', 'waits')), 'Claude waits for your answer');
  assert.equal(alertWords(alert(2, 'OpenCode', 'done')), 'OpenCode is done');
  assert.equal(alertWords(alert(3, 'Claude Code', 'failed')), 'Claude has failed');
  assert.equal(alertWords(alert(4, 'Antigravity', 'waits', 'Refactor the login')), 'Antigravity waits for your answer: Refactor the login');
});

test('a button says its own name and what happened to it: "Back up failed"', () => {
  assert.equal(alertWords(alert(5, 'Button', 'failed', 'Back up')), 'Back up failed');
  assert.equal(alertWords(alert(6, 'Button', 'failed', '')), 'A button failed', 'a button without a name has no name to say');
});

test('the time beside an alert: now, minutes, hours, yesterday, then days', () => {
  assert.equal(alertTime(PC - 20_000, PC), 'now');
  assert.equal(alertTime(PC - 4 * MIN, PC), '4 min');
  assert.equal(alertTime(PC - HOUR, PC), '1 h');
  assert.equal(alertTime(PC - 5 * HOUR, PC), '5 h');
  assert.equal(alertTime(PC - DAY - HOUR, PC), 'yesterday');
  assert.equal(alertTime(PC - 3 * DAY, PC), '3 days');
  assert.equal(alertTime(0, PC), '', 'no time from the PC: no time shown');
});

test('what waits comes first, then the others in their order; a chat is any alert that is not a button', () => {
  const list = [alert(1, 'OpenCode', 'done'), alert(2, 'Claude Code', 'waits'), alert(3, 'Button', 'failed', 'Back up')];
  const { waiting, others } = alertsSplit(list);
  assert.deepEqual(waiting.map((a) => a.id), [2]);
  assert.deepEqual(others.map((a) => a.id), [1, 3]);
  assert.equal(isChatAlert(alert(1, 'OpenCode', 'done')), true);
  assert.equal(isChatAlert(alert(3, 'Button', 'failed')), false);
});

test('the calm clock: the first alert that waits, and the next one with "and N more"', () => {
  const six = [alert(1, 'Claude Code', 'waits'), alert(2, 'Button', 'failed', 'Tests'), alert(3, 'OpenCode', 'done'),
    alert(4, 'Button', 'failed', 'Back up'), alert(5, 'OpenCode', 'done'), alert(6, 'Button', 'failed', 'Build')];
  assert.deepEqual(calmAlertLines(six), { waiting: 'Claude waits for your answer', under: 'Tests failed, and 4 more' });
  assert.deepEqual(calmAlertLines([alert(1, 'Claude Code', 'waits')]), { waiting: 'Claude waits for your answer', under: '' });
  assert.deepEqual(calmAlertLines([alert(3, 'OpenCode', 'done')]), { waiting: '', under: '' }, 'nothing waits: nothing in amber');
  assert.deepEqual(calmAlertLines([]), { waiting: '', under: '' });
});

test('a waiting chat has a short line for a narrow row: "Claude waits for you"; the others keep their line', async () => {
  const { alertWordsShort } = await import('../../public/js/deck/alert-words.js');
  assert.equal(alertWordsShort(alert(1, 'Claude Code', 'waits')), 'Claude waits for you');
  assert.equal(alertWordsShort(alert(1, 'Antigravity', 'waits', 'Refactor')), 'Antigravity waits for you');
  assert.equal(alertWordsShort(alert(2, 'Button', 'failed', 'Back up')), 'Back up failed');
  assert.equal(alertWordsShort(alert(3, 'OpenCode', 'done')), 'OpenCode is done');
});

test('a script says its words: the line is the words, with a picture of its own and no coral', () => {
  const says = alert(20, 'Script', 'says', 'Backup is done', false);
  assert.equal(alertWords(says), 'Backup is done');
  assert.equal(alertLook(says).icon, 'terminal-window');
  assert.notEqual(alertLook(says).colour, '#FF7A66');
});

test('GitHub: a review waits for you, with the project; two or more are counted from the number at the start of the name', () => {
  assert.equal(alertWords(alert(21, 'GitHub', 'waits', 'website', true)), 'A review waits for you: website');
  assert.equal(alertWords(alert(22, 'GitHub', 'waits', '2 reviews in acme/site', true)), '2 reviews wait for you');
  assert.equal(alertLook(alert(21, 'GitHub', 'waits', 'website', true)).icon, 'github-logo');
});

test('GitHub: a failed build is coral, a mention says where', () => {
  assert.equal(alertWords(alert(23, 'GitHub', 'failed', 'website', false)), 'Build failed: website');
  assert.equal(alertLook(alert(23, 'GitHub', 'failed', 'website', false)).colour, '#FF7A66');
  assert.equal(alertWords(alert(24, 'GitHub', 'mentioned', 'website', false)), 'Mentioned in website');
});

test('an unknown source or matter never breaks the line: its name, a neutral picture; an empty one is left out of the list', () => {
  const odd = alert(25, 'Mystery', 'odd', 'Some words', false);
  assert.equal(alertWords(odd), 'Some words');
  assert.equal(alertLook(odd).icon, 'bell');
  assert.equal(alertWords({}), '', 'a missing alert has no words and does not throw');
  const kept = shownAlerts([odd, alert(26, 'Mystery', 'odd', '', false), alert(27, 'Script', 'says', '', false), alert(28, 'Button', 'failed', 'Back up', false)]);
  assert.deepEqual(kept.map((a) => a.id), [25, 28], 'the nameless script and the nameless unknown one are left out');
});

test('a meeting that is soon says its title and the minutes to its start, counted on this phone', async () => {
  const { alertWords, alertLook, kindOf, shownAlerts } = await import('../../public/js/deck/alert-words.js');
  const meeting = (name, atMs) => ({ id: 9, source: 'Calendar', what: 'soon', name, needsYou: false, sinceMs: PC - MIN, atMs });
  assert.equal(kindOf(meeting('Team call', PC + 10 * MIN)), 'calendar');
  assert.equal(alertWords(meeting('Team call', PC + 10 * MIN), PC), 'Team call in 10 min');
  assert.equal(alertWords(meeting('Team call', PC + 9 * MIN + 30_000), PC), 'Team call in 10 min', 'a part of a minute counts as a minute');
  assert.equal(alertWords(meeting('Team call', PC + 5 * MIN), PC), 'Team call in 5 min');
  assert.equal(alertWords(meeting('Team call', PC), PC), 'Team call now', 'at the start it is now');
  assert.equal(alertWords(meeting('Team call', PC - 2 * MIN), PC), 'Team call now');
});

test('a meeting whose title is hidden says "Meeting", and nothing when the title is empty', async () => {
  const { alertWords } = await import('../../public/js/deck/alert-words.js');
  const meeting = (name, atMs) => ({ id: 9, source: 'Calendar', what: 'soon', name, needsYou: false, sinceMs: PC, atMs });
  assert.equal(alertWords(meeting('Meeting', PC + 5 * MIN), PC), 'Meeting in 5 min');
  assert.equal(alertWords(meeting('', PC + 5 * MIN), PC), 'Meeting in 5 min');
});

test('the minutes go down as the clock goes on, without a new list: 10 min, then 9 min a minute later', async () => {
  const { alertWords, alertTime, calmAlertLines } = await import('../../public/js/deck/alert-words.js');
  const soon = { id: 9, source: 'Calendar', what: 'soon', name: 'Team call', needsYou: false, sinceMs: PC, atMs: PC + 10 * MIN };
  assert.equal(alertWords(soon, PC), 'Team call in 10 min');
  assert.equal(alertWords(soon, PC + MIN), 'Team call in 9 min');
  assert.equal(alertWords(soon, PC + 9 * MIN + 1), 'Team call in 1 min');
  assert.equal(alertWords(soon, PC + 10 * MIN), 'Team call now');
  const chat = alert(1, 'Claude Code', 'waits');
  assert.deepEqual(calmAlertLines([chat, soon], PC), { waiting: 'Claude waits for your answer', under: 'Team call in 10 min' });
  assert.deepEqual(calmAlertLines([chat, soon], PC + MIN), { waiting: 'Claude waits for your answer', under: 'Team call in 9 min' }, 'the calm clock counts the same way');
});

test('a meeting has its own picture and a green, and it never waits: it is not amber', async () => {
  const { alertLook } = await import('../../public/js/deck/alert-words.js');
  const look = alertLook({ source: 'Calendar', what: 'soon', name: 'Team call', needsYou: false, sinceMs: PC, atMs: PC + MIN });
  assert.equal(look.icon, 'calendar-blank');
  assert.equal(look.colour, '#4FD69A');
});

test('a meeting is listed with the other alerts; without a start time it says its name only', async () => {
  const { alertWords, shownAlerts } = await import('../../public/js/deck/alert-words.js');
  const without = { id: 3, source: 'Calendar', what: 'soon', name: 'Team call', needsYou: false, sinceMs: PC, atMs: 0 };
  assert.equal(alertWords(without, PC), 'Team call');
  assert.equal(shownAlerts([without]).length, 1);
});

test('GitHub: a release that waits for approval says it on the line, amber with the rocket: "0.3.0 waits for your approval"', () => {
  const release = alert(26, 'GitHub', 'approval', '0.3.0', true);
  assert.equal(alertWords(release), '0.3.0 waits for your approval');
  assert.deepEqual(alertLook(release), { icon: 'rocket-launch', colour: '#FFBE55' });
  assert.equal(alertWords(alert(27, 'GitHub', 'approval', '', true)), 'A release waits for your approval');
});

test('only a GitHub release that waits for approval is an approval: a review is not', () => {
  assert.equal(isApprovalAlert(alert(26, 'GitHub', 'approval', '0.3.0', true)), true);
  assert.equal(isApprovalAlert(alert(21, 'GitHub', 'waits', 'website', true)), false);
  assert.equal(isApprovalAlert(alert(28, 'Button', 'approval', 'Back up', false)), false);
});

test('a Discord alert is told apart from the buttons, the chats and the rest (its row has the key that opens Discord)', () => {
  assert.equal(isDiscordAlert({ source: 'Discord', name: 'Sam', what: 'mention' }), true);
  assert.equal(isDiscordAlert({ source: 'Button' }), false);
  assert.equal(isDiscordAlert({ source: 'claude' }), false);
  assert.equal(isDiscordAlert(null), false);
});

// The chat programs of the host (CHAT_PROGRAMS in crates/host/src/connections.rs), read from there: a new one fails here until
// this phone knows it as a chat too.
const HOST_CHAT_PROGRAMS = [...readFileSync(new URL('../../../crates/host/src/connections.rs', import.meta.url), 'utf8')
  .match(/CHAT_PROGRAMS:[^=]*=\s*\[([^\]]*)\]/)[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);

test('every chat program of the host: its alert is a chat with words, a picture and a colour', async () => {
  const { programOf } = await import('../../public/js/deck/chats-model.js');
  assert.ok(HOST_CHAT_PROGRAMS.length >= 4, HOST_CHAT_PROGRAMS.join(', '));
  for (const source of HOST_CHAT_PROGRAMS) {
    const name = programOf(source).name;
    for (const what of ['waits', 'done', 'failed']) {
      const a = alert(1, source, what, 'Tests', what === 'waits');
      assert.equal(isChatAlert(a), true, `${source} ${what}`);
      assert.ok(alertWords(a, PC).startsWith(`${name} `), `${source} ${what}: ${alertWords(a, PC)}`);
      assert.equal(shownAlerts([a]).length, 1, `${source} ${what}`);
      const look = alertLook(a);
      assert.ok(look.icon && look.icon !== 'bell', `${source} ${what}: ${look.icon}`);
      assert.match(look.colour, /^#[0-9A-Fa-f]{6}$/, `${source} ${what}`);
    }
    assert.equal(alertWordsShort(alert(2, source, 'waits', '', true), PC), `${name} waits for you`);
  }
});

test('Codex is a chat program: its waiting alert says so and is not an unknown one', async () => {
  const { alertWordsShort: short } = await import('../../public/js/deck/alert-words.js');
  const codex = alert(3, 'Codex', 'waits', 'Build', true);
  assert.equal(isChatAlert(codex), true);
  assert.equal(alertWords(codex, PC), 'Codex waits for your answer: Build');
  assert.equal(short(codex, PC), 'Codex waits for you');
  assert.equal(alertLook(codex).icon, 'brain');
});
