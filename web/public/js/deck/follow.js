// A deck that follows the program in front of the PC (docs/features/decks-follow-and-file.md). The rules only, no screen:
// followStep says what the Deck does with the PC's news; deck.js carries it out. The Deck moves to the deck of the program
// in front, the header shows "Follows OBS Studio" for LINE_MS (deck/follow-line.js), and the deck goes back when the program
// leaves, if the person is still on that deck. A fresh page, or the first news after a reconnect, moves at once as a jump.
// A move that comes within HAND_MS of a change by hand, or while a finger, a sheet or a key holds the Deck, waits (`wait`):
// it goes when those are over, if the program is still in front; a change by hand while it waits drops it.
export const LINE_MS = 3000;     // "Follows OBS Studio" stays in the header this long
export const HAND_MS = 5_000;    // after the person changed the deck by hand, nothing moves by itself for this long
export const QUICK_MS = 1500;    // a change this soon after a move is a jump, not a slide

export const followStart = () => ({ seen: false, lost: false, key: '', owned: '', back: '', program: '', movedAt: -Infinity, wait: null });

/** `input`: { on, linked (the PC is connected), front (the PC's FrontDeck, null before any news), pages (the deck names),
 *  current (the deck in view), busy (a finger is down, a sheet is open or a key is held), handAt (ms of the last change by
 *  hand), now (ms) }. Returns { state, act }: act is null, { kind: 'move', deck, line, quick } (a slide, or a jump when
 *  quick; line is the words to show or null) or { kind: 'glow', deck } (the tab glows once; nothing moves). A waiting move
 *  (state.wait set) is looked at again with the same input once the hold is over. */
export function followStep(state, input) {
  const { on, linked, front, pages, current, busy, handAt = -Infinity, now } = input;
  if (!on) return { state: followStart(), act: null };
  // the link is gone: the last key is kept, and the next news after the reconnect moves at once
  if (!linked) return { state: { ...state, lost: true }, act: null };
  if (!front) return { state, act: null };
  const deck = front.deck || '', program = front.program || '';
  const key = deck ? `${deck}\n${program}` : '';
  const jump = !state.seen || state.lost;   // a fresh page, or the first news after a reconnect
  const seen = { ...state, seen: true, lost: false };
  // a followed deck that was removed is not come back to
  const kept0 = seen.owned && !pages.includes(seen.owned) ? { ...seen, owned: '', back: '' } : seen;
  // a change by hand after the wait began is the person's will: the followed deck is let go, the wait with it
  const kept = kept0.wait && kept0.wait.hand !== handAt ? { ...kept0, owned: '', back: '', wait: null } : kept0;
  const held = busy || now - handAt < HAND_MS;
  const due = !!kept.wait && !held;
  if (key === kept.key && !due) return { state: kept, act: null };
  const next = { ...kept, key, wait: null };
  const want = deck && pages.includes(deck) ? deck : '';
  if (want && want === kept.owned) return { state: { ...next, program }, act: null };   // another program of the same deck
  if (want) {
    const back = kept.owned ? kept.back : current;
    const owned = { ...next, owned: want, back: want === current ? '' : back, program, movedAt: now };
    if (want === current) return { state: owned, act: null };   // already in view: nothing moves
    if (held) return { state: { ...next, program, wait: { hand: handAt } }, act: { kind: 'glow', deck: want } };
    return { state: owned, act: { kind: 'move', deck: want, line: `Follows ${program}`, quick: jump || now - kept.movedAt < QUICK_MS } };
  }
  if (kept.owned) {
    // the program left the front: back to the deck it was on, while the person is still there
    const back = kept.back && pages.includes(kept.back) && current === kept.owned ? kept.back : '';
    const after = { ...next, owned: '', back: '', program: '' };
    if (!back) return { state: after, act: null };
    if (held) return { state: { ...next, program: '', wait: { hand: handAt } }, act: { kind: 'glow', deck: back } };
    return { state: { ...after, movedAt: now }, act: { kind: 'move', deck: back, line: null, quick: false } };
  }
  return { state: { ...next, program }, act: null };
}
