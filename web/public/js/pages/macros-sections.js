// Sections of the macro catalog and the page state. Pure: tested in web/test/pages/macros-sections.test.js.
// Port of the Android MacroSections and MacrosPageState rules.

/** Ungrouped macros first with no heading, then named groups in first-seen order. Host order is kept. */
export function macroSections(macros) {
  const ungrouped = macros.filter((macro) => !(macro.group ?? '').trim());
  const groups = new Map();
  for (const macro of macros) {
    const name = (macro.group ?? '').trim();
    if (!name) continue;
    if (!groups.has(name)) groups.set(name, []);
    groups.get(name).push(macro);
  }
  const sections = [];
  if (ungrouped.length > 0) sections.push({ group: '', macros: ungrouped });
  for (const [group, members] of groups) sections.push({ group, macros: members });
  return sections;
}

/** `loading` until the PC sends a catalog, `empty` for a catalog with no macros, otherwise `grid`. */
export function macrosPageState(catalog) {
  if (!catalog) return 'loading';
  if ((catalog.macros ?? []).length === 0) return 'empty';
  return 'grid';
}

/** Which keys enter, leave and stay when the catalog changes, so the page can fade them in and out. */
export function planKeyChanges(previousIds, nextIds) {
  const before = new Set(previousIds);
  const after = new Set(nextIds);
  return {
    entering: nextIds.filter((id) => !before.has(id)),
    leaving: previousIds.filter((id) => !after.has(id)),
    staying: nextIds.filter((id) => before.has(id)),
  };
}
