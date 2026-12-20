// Every sentence the Macros page shows. Plain words, no exclamation marks, no dashes, no jargon.
// Tested in web/test/pages/macros-copy.test.js.

export const MACROS_COPY = Object.freeze({
  loading: Object.freeze({
    title: 'Loading macros',
    body: 'Keep this page open while your PC sends its macro list.',
  }),
  empty: Object.freeze({
    title: 'No macros on this PC yet',
    body: 'Make buttons in Open Deck on your PC and they show up here.',
  }),
  running: 'Running {label}',
  confirmTitle: 'Run {label}?',
  confirmNoPc: 'This will run on your PC.',
  confirmRun: 'Run',
  confirmCancel: 'Cancel',
  finished: '{label} finished on your PC.',
  failed: '{label} did not finish. Open Deck on your PC has the details.',
  timedOut: '{label} took too long and was stopped.',
  startFailed: 'That macro could not start. Try again in a moment.',
});

/** The result toast for a finished run. Failures are errors, so they stay a little longer. */
export function macroRunToast(label, outcome) {
  if (outcome === 'succeeded') return { kind: 'info', message: MACROS_COPY.finished.replace('{label}', label) };
  if (outcome === 'timedOut') return { kind: 'error', message: MACROS_COPY.timedOut.replace('{label}', label) };
  return { kind: 'error', message: MACROS_COPY.failed.replace('{label}', label) };
}

/** The body of the confirm sheet: the macro's description, then the sentence about the PC. */
export function confirmBody(description) {
  const text = typeof description === 'string' ? description.trim() : '';
  if (!text) return MACROS_COPY.confirmNoPc;
  const ended = /[.!?]$/.test(text) ? text : `${text}.`;
  return `${ended} ${MACROS_COPY.confirmNoPc}`;
}
