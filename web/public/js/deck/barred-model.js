// A button the person has not allowed yet (a deck added from a file) is drawn as a plain key for every kind: its own kind (a
// wheel, a slider, one of a few, a tile) is not built at all, so nothing of it can be touched or watched. The key says
// "Not allowed yet" under its name (deck.js). When it is allowed the next list draws the real one.
import { levelKind } from './level-model.js';
import { tileKindOf } from './tiles-model.js';
import { isAppKey } from './app-model.js';

export const isBarred = (macro) => macro?.notAllowed === true;

/** What the Deck draws for a macro: 'key', 'level' (a wheel, slider or one of a few) or 'tile'. */
export function drawnAs(macro) {
  if (isBarred(macro)) return 'key';
  if (levelKind(macro)) return 'level';
  if (tileKindOf(macro) && !isAppKey(macro)) return 'tile';
  return 'key';
}
