// The PC page as data: the readings, the AI limits and the power buttons, from the PC's last news. Pure, no DOM.
// The rules are tested in web/test/pc/model.test.js. Thresholds and words are set here.
import { classifySensor, classifyVolumes, primaryTemperatureIndex } from '../pages/system-model.js';
import { clampPercent, providerName, sortProviders, windowName } from '../pages/usage-format.js';
import { powerSectionState } from '../pages/system-power.js';

const GIB = 1024 ** 3, GB = 1e9, TB = 1e12;
const DASH = '–';   // an en dash: nothing known yet
const MIN = 60_000, HOUR = 3_600_000, DAY = 86_400_000;
const OLD_MS = 10 * MIN;   // numbers this old, or older, are shown as out of date

// The power buttons the PC can do, in a fixed order. Lock asks nothing first (`ask` is null); the others ask.
export const POWER = Object.freeze([
  Object.freeze({ action: 'POWER_ACTION_LOCK', name: 'Lock', icon: 'lock-simple', color: 'slate', ask: null }),
  Object.freeze({ action: 'POWER_ACTION_SUSPEND', name: 'Sleep', icon: 'moon', color: 'violet', ask: 'Put the PC to sleep?' }),
  Object.freeze({ action: 'POWER_ACTION_RESTART', name: 'Restart', icon: 'arrow-clockwise', color: 'amber', ask: 'Restart the PC?' }),
  Object.freeze({ action: 'POWER_ACTION_POWER_OFF', name: 'Turn off', icon: 'power', color: 'coral', ask: 'Turn the PC off?' }),
]);

// the PC's window labels in plain words, on the phone only. In a group the words go small: "Gemini Models, this week".
// Any other label stays as the PC sends it.
const PLAIN = Object.freeze({ '5-hour': ['5 hours', '5 hours'], Weekly: ['This week', 'this week'], Monthly: ['This month', 'this month'] });
function plainName(window, inGroup) {
  const label = windowName(window);
  const words = PLAIN[label];
  return words ? words[inGroup ? 1 : 0] : label;
}

// The services that have a colour of their own (CSS data-ai, in look.css). Any other service is 'other' and keeps the cyan.
const AI_SERVICES = new Set(['claude', 'opencode', 'antigravity']);
export function aiService(id) {
  return AI_SERVICES.has(id) ? id : 'other';
}

// one decimal, and a trailing .0 dropped: 17.3, 32
const oneDecimal = (x) => x.toFixed(1).replace(/\.0$/, '');
// whole numbers once they get long, so that a real PC's figures stay on one line
const wholeFrom = (x, from) => (x >= from ? String(Math.round(x)) : oneDecimal(x));
const finite = (x) => Number.isFinite(x);
const dash = (label) => ({ label, big: DASH, small: '', percent: null, graph: false });

/** The four readings in the PC page's order. Before any news all four show a dash. Graphics is left out when the PC
 *  reports neither its load nor a temperature for it. Processor and Graphics have a graph; Memory and Disk a meter. */
export function statsOf(system) {
  if (!system) return [dash('Processor'), dash('Graphics'), dash('Memory'), dash('Disk')];
  const sensors = Array.isArray(system.sensors) ? system.sensors : [];
  const sections = sensors.map(classifySensor);
  const degrees = (section) => {
    const at = primaryTemperatureIndex(section, sensors, sections);
    return at === null || at === undefined ? null : Math.round(sensors[at].value);
  };
  const out = [];

  const cpuTemp = degrees('CPU');
  const cpu = finite(system.cpuUsagePercent) ? Math.round(clampPercent(system.cpuUsagePercent)) : null;
  out.push({ label: 'Processor', big: cpu === null ? DASH : `${cpu}%`, small: cpuTemp === null ? '' : `${cpuTemp} °C`, percent: cpu, graph: true });

  const gpuTemp = degrees('GPU');
  if (finite(system.gpuUsagePercent)) {
    const gpu = Math.round(clampPercent(system.gpuUsagePercent));
    out.push({ label: 'Graphics', big: `${gpu}%`, small: gpuTemp === null ? '' : `${gpuTemp} °C`, percent: gpu, graph: true });
  } else if (gpuTemp !== null) {
    out.push({ label: 'Graphics', big: `${gpuTemp} °C`, small: '', percent: clampPercent(gpuTemp), graph: true });
  }

  const used = system.memoryUsedBytes, total = system.memoryTotalBytes;
  if (finite(used) && total > 0) {
    out.push({ label: 'Memory', big: wholeFrom(used / GIB, 100), small: `of ${wholeFrom(total / GIB, 10)} GB`, percent: clampPercent((used / total) * 100), graph: false });
  } else {
    out.push(dash('Memory'));
  }

  // the disk that holds C: or /, else the largest; powers of 1000, and TB from a terabyte
  const volumes = classifyVolumes(Array.isArray(system.disks) ? system.disks : []).primary;
  const at = volumes.find(({ volume }) => volume.value.mount === '/' || /^c:/i.test(String(volume.value.mount))) ?? volumes[0];
  if (at) {
    const { usedBytes, totalBytes } = at.volume.value;
    const tb = totalBytes >= TB, unit = tb ? TB : GB;
    const fmt = (x, from) => (tb ? wholeFrom(x / unit, from) : String(Math.round(x / unit)));
    out.push({ label: 'Disk', big: fmt(usedBytes, 100), small: `of ${fmt(totalBytes, 10)} ${tb ? 'TB' : 'GB'}`, percent: clampPercent((usedBytes / totalBytes) * 100), graph: false });
  } else {
    out.push(dash('Disk'));
  }
  return out;
}

/** How long ago a provider's numbers were taken, when that is OLD_MS or more; null while they are newer or the PC gave no time. */
export function ageOf(provider, pcNow) {
  const taken = provider?.updatedAtMs ?? 0;
  if (!(taken > 0)) return null;
  const age = pcNow - taken;
  return age >= OLD_MS ? age : null;
}

// "From 12 minutes ago", "From 2 hours ago", "From 3 days ago": the words for numbers that are out of date.
export function agoText(ms) {
  const minutes = Math.floor(ms / MIN);
  if (minutes < 60) return `From ${minutes} ${minutes === 1 ? 'minute' : 'minutes'} ago`;
  const hours = Math.floor(ms / HOUR);
  if (hours < 24) return `From ${hours} ${hours === 1 ? 'hour' : 'hours'} ago`;
  const days = Math.floor(ms / DAY);
  return `From ${days} ${days === 1 ? 'day' : 'days'} ago`;
}

/** A window whose reset time came after its numbers were taken and has passed: it has started again, so its numbers say nothing. */
export function startedAgain(window, provider, pcNow) {
  const reset = window?.resetsAtMs ?? 0;
  return reset > 0 && reset <= pcNow && reset > (provider?.updatedAtMs ?? 0);
}

// "Resets in 1 h 48 min", "Resets in 2 days", "Resets in 59 min", "Resets now". Nothing when the PC gave no time.
export function resetTime(resetsAtMs, now) {
  if (!(resetsAtMs > 0)) return '';
  const diff = resetsAtMs - now;
  if (diff < MIN) return 'Resets now';
  if (diff < HOUR) return `Resets in ${Math.floor(diff / MIN)} min`;
  if (diff < DAY) {
    const h = Math.floor(diff / HOUR), m = Math.floor((diff % HOUR) / MIN);
    return m ? `Resets in ${h} h ${m} min` : `Resets in ${h} h`;
  }
  const d = Math.floor(diff / DAY);
  return `Resets in ${d} ${d === 1 ? 'day' : 'days'}`;
}

// The reset line of one window. From 90 percent it says so first; at the limit, used up.
function resetLine(window, percent, pcNow) {
  const limit = window.status === 'WINDOW_STATUS_LIMIT_REACHED' || percent >= 100;
  const word = limit ? 'Used up.' : percent >= 90 ? 'Nearly used up.' : '';
  const time = resetTime(window.resetsAtMs, pcNow);
  if (!time) return word;
  return word ? `${word} ${time}` : time;
}

// Why a provider has no numbers, in plain words (never the PC's own text).
function noteFor(state, name) {
  if (state === 'USAGE_STATE_AUTH_REQUIRED') return `Sign in to ${name} on the PC.`;
  if (state === 'USAGE_STATE_UNAVAILABLE') return 'Not set up on the PC.';
  return 'No numbers right now. The PC tries again by itself.';
}

/** One entry per provider, in sortProviders order: { id, name, rows, note, ago }. A row is one window:
 *  { key, name, percent, used, reset, started }. With more than one group the row is named `<group>, <window>`.
 *  `ago` is the words for numbers that are out of date ("From 12 minutes ago"), else null. `pcNow` is the PC's clock
 *  now (the store's pcClockOffsetMs added to this phone's clock). */
export function limitsOf(usage, pcNow) {
  const providers = Array.isArray(usage?.providers) ? usage.providers : [];
  return sortProviders(providers).map((provider) => {
    const name = providerName(provider);
    const groups = (provider.groups ?? []).filter((group) => (group.windows ?? []).length > 0);
    const rows = [];
    groups.forEach((group, g) => {
      const label = String(group.label ?? '').trim();
      group.windows.forEach((window, w) => {
        const started = startedAgain(window, provider, pcNow);
        const percent = started ? 0 : clampPercent(window.usedPercent);
        rows.push({
          key: `g${g}w${w}`,
          name: groups.length > 1 && label ? `${label}, ${plainName(window, true)}` : plainName(window, false),
          percent,
          used: started ? DASH : `${Math.round(percent)}% used`,
          reset: started ? 'Has started again since' : resetLine(window, percent, pcNow),
          started,
        });
      });
    });
    const age = rows.length ? ageOf(provider, pcNow) : null;
    return { id: provider.id, name, rows, note: rows.length ? null : noteFor(provider.state, name), ago: age === null ? null : agoText(age) };
  });
}

/** The tablet's side column says the limits shortly, from limitsOf: one line per window with the service, its use and its
 *  period, `old` when its numbers are out of date; a service without numbers has one line with its note. */
export function limitLines(list) {
  return list.flatMap((p) => (p.rows.length
    ? p.rows.map((r) => ({ key: `${p.id} ${r.key}`, id: p.id, name: p.name, period: r.name, used: r.used, percent: r.percent, old: p.ago !== null }))
    : [{ key: p.id, id: p.id, name: p.name, note: p.note }]));
}

/** The power buttons the PC lets this device use: none without the power scope. */
export function powerOf(state) {
  return powerSectionState(state).granted ? POWER.map((p) => ({ ...p })) : [];
}

// A PC that sleeps, restarts or turns off can be gone before its answer arrives: these mean no answer came, not a refusal.
const NO_ANSWER = new Set(['LOST', 'TIMEOUT', 'NOT_CONNECTED']);

/** How a power request ended, from the store's answer: 'sent', 'failed' (the PC refused), or 'quiet' (nothing to say). */
export function powerOutcome(result) {
  if (result.ok) return 'sent';
  return NO_ANSWER.has(result.code) ? 'quiet' : 'failed';
}
