package com.rijhan.deck.ui.pages.macros

import com.rijhan.deck.proto.MacroList

/** What the Macros page shows for the catalog it has. */
enum class MacrosPageState {
    /** No catalog has arrived from the PC yet. */
    LOADING,

    /** The PC sent a catalog with no macros. */
    EMPTY,

    /** The group filter matches no macro. */
    GROUP_EMPTY,

    /** At least one macro is visible. */
    GRID,
}

fun macrosPageState(macros: MacroList?, groupFilter: String?): MacrosPageState = when {
    macros == null -> MacrosPageState.LOADING
    macros.macrosCount == 0 -> MacrosPageState.EMPTY
    groupFilter != null && macros.macrosList.none { macro -> macro.group == groupFilter } ->
        MacrosPageState.GROUP_EMPTY
    else -> MacrosPageState.GRID
}
