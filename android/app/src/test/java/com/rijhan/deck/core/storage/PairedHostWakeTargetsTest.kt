package com.rijhan.deck.core.storage

import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.WakeTarget
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

class PairedHostWakeTargetsTest {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    @Test
    fun wakeTargetsRoundTripThroughStoredJson() {
        val host = PairedHost(
            hostId = "host-1",
            hostName = "Desk",
            fingerprintHex = "a".repeat(64),
            addresses = listOf("192.168.1.10:9443"),
            deviceId = "device-1",
            deviceName = "Test Phone",
            grantedScopeNumbers = listOf(1, 2, 3, 4, 5),
            wakeTargets = listOf(
                WakeTarget(mac = "aa:bb:cc:dd:ee:01", broadcast = "192.168.1.255"),
                WakeTarget(mac = "02:11:22:33:44:55", broadcast = "10.0.255.255"),
            ),
        )

        val decoded = json.decodeFromString<PairedHost>(json.encodeToString(host))

        assertEquals(host, decoded)
        assertEquals(2, decoded.wakeTargets.size)
    }

    @Test
    fun storedJsonWithoutWakeTargetsDecodesToAnEmptyList() {
        val legacy = """
            {"hostId":"host-1","hostName":"Desk","fingerprintHex":"${"a".repeat(64)}",
             "addresses":["192.168.1.10:9443"],"deviceId":"device-1",
             "deviceName":"Test Phone","grantedScopeNumbers":[1,2,3,4,5]}
        """.trimIndent()

        val decoded = json.decodeFromString<PairedHost>(legacy)

        assertEquals(emptyList<WakeTarget>(), decoded.wakeTargets)
    }
}
