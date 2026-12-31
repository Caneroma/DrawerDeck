// The alerts a phone shows: the words of one alert (who and what, then the name), the time beside it, what waits and what
// does not, and the two lines of the calm clock. Pure: no DOM. The keys and the sheet are in deck/alert-key.js and
// deck/alerts-sheet.js; the PC's list (store `alerts`) comes from core/alerts.js. Tested in web/test/deck/alert-words.test.js.
// The PC's text is data: it is put in as text only, never as HTML.
import { knownProgram, programOf } from './chats-model.js';

const MIN = 60_000, HOUR = 3_600_000, DAY = 86_400_000;
const BUTTON = 'Button', SCRIPT = 'Script', GITHUB = 'GitHub', CALENDAR = 'Calendar', DISCORD = 'Discord';
const FAILED_COLOUR = '#FF7A66';   // a failed button or build: the coral of a failure
const DONE_COLOUR = '#52CDEB';     // a finished button: the cyan of a finished thing
const SCRIPT_COLOUR = '#52CDEB';   // a script's words: cyan, not coral
const GITHUB_COLOUR = '#D5DDEE';   // a GitHub matter that is not a failure: the light slate
const APPROVAL_COLOUR = '#FFBE55';   // a release that waits for the person's approval: the amber of a waiting thing
const DISCORD_COLOUR = '#AC93FF';   // a Discord alert: the violet of Discord's own picture in the deck
const CALENDAR_COLOUR = '#4FD69A';   // a meeting that is soon: the green of the calendar
const NEUTRAL = Object.freeze({ icon: 'bell', colour: '#A3B0CB' });   // a source or matter this phone does not know

/** Where an alert comes from, as this phone names it: 'chat' (a program of chats-model.js: Claude, OpenCode, Codex, Antigravity), 'button', 'script', 'github',
 *  'calendar' or 'other' (a source this phone does not know; its words are the name). */
export function kindOf(alert) {
  const source = String(alert?.source ?? '').trim();
  if (source === BUTTON) return 'button';
  if (source === SCRIPT) return 'script';
  if (source === GITHUB) return 'github';
  if (source === CALENDAR) return 'calendar';
  if (source === DISCORD) return 'discord';
  if (knownProgram(source)) return 'chat';
  return 'other';
}

/**
 * A Discord alert's line: the PC sends the finished sentence as `name` ("Sam mentioned you", "Message from Alex", with ": text"
 * when the person allowed it, cut to 60 letters). The page shows it as it is.
 */
export function discordWordsOf(alert) {
  return String(alert?.name ?? '').trim() || 'Discord';
}

/** Whether an alert is a GitHub release that waits for the person's approval: a tap goes to its project's tile (alerts-sheet.js). */
export function isApprovalAlert(alert) {
  return kindOf(alert) === 'github' && alert?.what === 'approval';
}

/** Whether an alert is one of Discord's (its row has the key that opens Discord). */
export function isDiscordAlert(alert) {
  return kindOf(alert) === 'discord';
}

/** Whether an alert is one of an AI chat (its source is the chat's program), not a button. */
export function isChatAlert(alert) {
  return kindOf(alert) === 'chat';
}

// the words of a GitHub matter: a review that waits (the name is the project, or the count and the project of several), a
// failed build of the person's own pull request, a mention. Any other matter says its name.
function githubWords(what, name) {
  if (what === 'waits') {
    const count = Number(/^(\d+) reviews?\b/.exec(name)?.[1]);
    if (count > 1) return `${count} reviews wait for you`;
    return name ? `A review waits for you: ${name}` : 'A review waits for you';
  }
  if (what === 'failed') return name ? `Build failed: ${name}` : 'Build failed';
  if (what === 'mentioned') return name ? `Mentioned in ${name}` : 'Mentioned on GitHub';
  if (what === 'approval') return name ? `${name} waits for your approval` : 'A release waits for your approval';
  return name;
}

// the words of a meeting that is soon: its title (or "Meeting" when the title is hidden) and the minutes until its start, counted on this phone from the
// PC's start time (`atMs`): "Team call in 10 min", "Team call now" from the start on.
function calendarWords(name, atMs, pcNow) {
  const who = name || 'Meeting';
  const start = Number(atMs);
  if (!(start > 0)) return who;
  const left = start - pcNow;
  if (left <= 0) return `${who} now`;
  return `${who} in ${Math.ceil(left / MIN)} min`;
}

/** The words of one alert on one line: "Claude waits for your answer", "OpenCode is done", "Claude has failed". A chat's
 *  title follows after a colon; a button is its name and what happened: "Back up failed". A script says its words; GitHub
 *  says what waits or failed on which project; a meeting says its title and the minutes to its start (`pcNow` is this
 *  phone's clock, set to the PC's). "" when there is nothing to say (see shownAlerts). */
export function alertWords(alert, pcNow = Date.now()) {
  const name = String(alert?.name ?? '').trim();
  const kind = kindOf(alert);
  if (kind === 'calendar') return calendarWords(name, alert.atMs, pcNow);
  if (kind === 'button') {
    const what = alert.what === 'done' ? 'is done' : 'failed';
    return `${name || 'A button'} ${what}`;
  }
  if (kind === 'script' || kind === 'other') return name;
  if (kind === 'discord') return discordWordsOf(alert);
  if (kind === 'github') return githubWords(alert.what, name);
  const who = programOf(alert.source).name;
  const verb = { waits: 'waits for your answer', done: 'is done', failed: 'has failed' }[alert.what] ?? 'needs a look';
  return name ? `${who} ${verb}: ${name}` : `${who} ${verb}`;
}

/** A picture and a colour for one alert: { icon, colour }. A chat is its program's; a button is coral when it failed; a script
 *  and GitHub have pictures of their own; an unknown one gets a neutral bell. */
export function alertLook(alert) {
  const kind = kindOf(alert);
  if (kind === 'chat') {
    const program = programOf(alert.source);
    return { icon: program.icon, colour: program.color, logo: program.logo };
  }
  if (kind === 'button') return alert.what === 'done' ? { icon: 'check-circle', colour: DONE_COLOUR } : { icon: 'warning', colour: FAILED_COLOUR };
  if (kind === 'script') return { icon: 'terminal-window', colour: SCRIPT_COLOUR };
  if (kind === 'github' && alert.what === 'approval') return { icon: 'rocket-launch', colour: APPROVAL_COLOUR };
  if (kind === 'github') return { icon: 'github-logo', colour: alert.what === 'failed' ? FAILED_COLOUR : GITHUB_COLOUR };
  if (kind === 'calendar') return { icon: 'calendar-blank', colour: CALENDAR_COLOUR };
  if (kind === 'discord') return { icon: 'discord-logo', colour: DISCORD_COLOUR };
  return NEUTRAL;
}

/** The alerts this phone shows: those with something to say. An alert whose words are empty (a source or matter this phone does
 *  not know, with no name) is left out; nothing else is. */
export function shownAlerts(list) {
  return (Array.isArray(list) ? list : []).filter((alert) => alertWords(alert) !== '');
}

/** The shorter line of a waiting chat, for a row too narrow for the whole one: "Claude waits for you". The rest is as alertWords. */
export function alertWordsShort(alert, pcNow = Date.now()) {
  if (kindOf(alert) !== 'chat' || alert.what !== 'waits') return alertWords(alert, pcNow);
  return `${programOf(alert.source).name} waits for you`;
}

/** How long ago, for a glance: "now", "4 min", "1 h", "yesterday", "3 days". '' when the PC sent no time. */
export function alertTime(sinceMs, pcNow) {
  const since = Number(sinceMs);
  if (!(since > 0)) return '';
  const ago = Math.max(0, pcNow - since);
  if (ago < MIN) return 'now';
  if (ago < HOUR) return `${Math.floor(ago / MIN)} min`;
  if (ago < DAY) return `${Math.floor(ago / HOUR)} h`;
  if (ago < 2 * DAY) return 'yesterday';
  return `${Math.floor(ago / DAY)} days`;
}

/** The list as the PC sent it, split: what waits (in its order) and the others (in theirs). */
export function alertsSplit(list) {
  const all = Array.isArray(list) ? list : [];
  return { waiting: all.filter((a) => a.needsYou), others: all.filter((a) => !a.needsYou) };
}

/** The calm clock's two lines: the first alert that waits, and under it the next one with "and N more". Nothing in amber
 *  when nothing waits. */
export function calmAlertLines(list, pcNow = Date.now()) {
  const first = alertsSplit(list).waiting[0];
  if (!first) return { waiting: '', under: '' };
  const rest = list.filter((a) => a !== first);
  const next = rest[0];
  const under = next ? alertWords(next, pcNow) + (rest.length > 1 ? `, and ${rest.length - 1} more` : '') : '';
  return { waiting: alertWords(first, pcNow), under };
}
