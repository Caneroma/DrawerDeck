package com.rijhan.deck.core.net

import org.junit.Assert.assertEquals
import org.junit.Test

class AddressHealingTest {
    @Test
    fun discoveredAddressesComeFirstInDiscoveredOrderThenSavedOnesNotAlreadyPresent() {
        val merged = AddressHealing.mergeAddresses(
            stored = listOf("10.0.0.1:9443", "10.0.0.2:9443"),
            discovered = listOf("10.0.0.3:9443", "10.0.0.1:9443"),
        )

        assertEquals(listOf("10.0.0.3:9443", "10.0.0.1:9443", "10.0.0.2:9443"), merged)
    }

    @Test
    fun blankEntriesAreDroppedAndValuesAreTrimmed() {
        val merged = AddressHealing.mergeAddresses(
            stored = listOf(" ", " 10.0.0.1:9443 ", ""),
            discovered = listOf("", "  "),
        )

        assertEquals(listOf("10.0.0.1:9443"), merged)
    }

    @Test
    fun duplicateDiscoveredEntriesAreRemoved() {
        val merged = AddressHealing.mergeAddresses(
            stored = emptyList(),
            discovered = listOf("10.0.0.5:9443", "10.0.0.5:9443"),
        )

        assertEquals(listOf("10.0.0.5:9443"), merged)
    }

    @Test
    fun resultIsCappedAtEightKeepingDiscoveredAddressesFirst() {
        val stored = (1..10).map { "10.0.0.$it:9443" }
        val discovered = listOf("192.168.1.20:9443", "192.168.1.21:9443")

        val merged = AddressHealing.mergeAddresses(stored, discovered)

        assertEquals(8, AddressHealing.MAX_ADDRESSES)
        assertEquals(8, merged.size)
        assertEquals(discovered, merged.take(2))
        assertEquals(stored.take(6), merged.drop(2))
    }

    @Test
    fun customCapIsRespectedAndZeroCapKeepsNothing() {
        val stored = listOf("10.0.0.1:9443", "10.0.0.2:9443")

        assertEquals(listOf("10.0.0.1:9443"), AddressHealing.mergeAddresses(stored, emptyList(), cap = 1))
        assertEquals(emptyList<String>(), AddressHealing.mergeAddresses(stored, emptyList(), cap = 0))
    }

    @Test
    fun emptyInputsGiveAnEmptyList() {
        assertEquals(emptyList<String>(), AddressHealing.mergeAddresses(emptyList(), emptyList()))
    }
}
