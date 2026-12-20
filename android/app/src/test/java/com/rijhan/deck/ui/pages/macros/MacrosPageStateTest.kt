package com.rijhan.deck.ui.pages.macros

import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import org.junit.Assert.assertEquals
import org.junit.Test

class MacrosPageStateTest {
    private fun list(vararg ids: String): MacroList = MacroList.newBuilder()
        .addAllMacros(ids.map { id -> Macro.newBuilder().setId(id).setLabel(id).setGroup("Dev").build() })
        .build()

    @Test
    fun nullCatalogIsLoading() {
        assertEquals(MacrosPageState.LOADING, macrosPageState(macros = null, groupFilter = null))
        assertEquals(MacrosPageState.LOADING, macrosPageState(macros = null, groupFilter = "Dev"))
    }

    @Test
    fun receivedCatalogWithZeroMacrosIsEmpty() {
        assertEquals(MacrosPageState.EMPTY, macrosPageState(macros = list(), groupFilter = null))
    }

    @Test
    fun catalogWithMacrosShowsGrid() {
        assertEquals(MacrosPageState.GRID, macrosPageState(macros = list("a"), groupFilter = null))
    }

    @Test
    fun filterWithNoMatchingMacrosIsGroupEmpty() {
        assertEquals(MacrosPageState.GROUP_EMPTY, macrosPageState(macros = list("a"), groupFilter = "Media"))
        assertEquals(MacrosPageState.GRID, macrosPageState(macros = list("a"), groupFilter = "Dev"))
    }
}
