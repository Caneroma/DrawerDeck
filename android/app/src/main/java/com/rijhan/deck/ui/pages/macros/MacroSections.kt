package com.rijhan.deck.ui.pages.macros

import com.rijhan.deck.proto.Macro

/** A run of macros under one group heading. The ungrouped section has an empty [group]. */
data class MacroSection(
    val group: String,
    val macros: List<Macro>,
)

/**
 * Splits the host catalog into sections. Ungrouped macros come first with no
 * heading. Named groups follow in the order they first appear. Macros keep
 * host order inside their section.
 */
fun macroSections(macros: List<Macro>): List<MacroSection> {
    val ungrouped = macros.filter { macro -> macro.group.isBlank() }
    val named = macros
        .filter { macro -> macro.group.isNotBlank() }
        .groupBy { macro -> macro.group.trim() }
    return buildList {
        if (ungrouped.isNotEmpty()) add(MacroSection(group = "", macros = ungrouped))
        named.forEach { (group, members) -> add(MacroSection(group = group, macros = members)) }
    }
}
