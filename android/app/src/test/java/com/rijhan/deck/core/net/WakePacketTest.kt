package com.rijhan.deck.core.net

import com.rijhan.deck.proto.WakeTarget as ProtoWakeTarget
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WakePacketTest {
    @Test
    fun magicPacketIsSixFFBytesThenSixteenCopiesOfTheMac() {
        val packet = buildMagicPacket("aa:bb:cc:dd:ee:ff")

        assertEquals(102, packet.size)
        for (i in 0 until 6) {
            assertEquals(0xFF.toByte(), packet[i])
        }
        val mac = byteArrayOf(
            0xaa.toByte(), 0xbb.toByte(), 0xcc.toByte(),
            0xdd.toByte(), 0xee.toByte(), 0xff.toByte(),
        )
        for (copy in 0 until 16) {
            for (i in 0 until 6) {
                assertEquals(mac[i], packet[6 + copy * 6 + i])
            }
        }
    }

    @Test
    fun magicPacketAcceptsUppercaseAndHyphenatedMac() {
        val colon = buildMagicPacket("02:11:22:33:44:55")
        val hyphen = buildMagicPacket("02-11-22-33-44-55")

        assertArrayEquals(colon, hyphen)
        assertEquals(102, colon.size)
    }

    @Test
    fun invalidMacIsRejected() {
        for (bad in listOf(
            "",
            "aa:bb:cc:dd:ee",
            "aa:bb:cc:dd:ee:ff:00",
            "gg:bb:cc:dd:ee:ff",
            "00:00:00:00:00:00",
            "01:00:5e:00:00:01",
            "aabbccddeeff",
            "aa:bb-cc:dd:ee:ff",
        )) {
            try {
                buildMagicPacket(bad)
                throw AssertionError("expected rejection for '$bad'")
            } catch (_: IllegalArgumentException) {
                // Expected.
            }
        }
    }

    @Test
    fun wakeTargetsAreParsedValidatedAndDeduplicated() {
        val parsed = parseWakeTargets(
            listOf(
                ProtoWakeTarget.newBuilder()
                    .setMac("AA:BB:CC:DD:EE:01")
                    .setBroadcast(" 192.168.1.255 ")
                    .build(),
                ProtoWakeTarget.newBuilder()
                    .setMac("aa:bb:cc:dd:ee:01")
                    .setBroadcast("192.168.1.255")
                    .build(),
                ProtoWakeTarget.newBuilder()
                    .setMac("bad")
                    .setBroadcast("192.168.1.255")
                    .build(),
                ProtoWakeTarget.newBuilder()
                    .setMac("02:11:22:33:44:55")
                    .setBroadcast("0.0.0.0")
                    .build(),
                ProtoWakeTarget.newBuilder()
                    .setMac("02:11:22:33:44:55")
                    .setBroadcast("127.0.0.1")
                    .build(),
                ProtoWakeTarget.newBuilder()
                    .setMac("02:11:22:33:44:55")
                    .setBroadcast("255.255.255.255")
                    .build(),
                ProtoWakeTarget.newBuilder()
                    .setMac("02:11:22:33:44:55")
                    .setBroadcast("10.0.255.255")
                    .build(),
            ),
        )

        assertEquals(
            listOf(
                WakeTarget(mac = "aa:bb:cc:dd:ee:01", broadcast = "192.168.1.255"),
                WakeTarget(mac = "02:11:22:33:44:55", broadcast = "10.0.255.255"),
            ),
            parsed,
        )
    }

    @Test
    fun wakePortAndRepeatSettingsMatchThePlan() {
        assertEquals(9, WAKE_PORT)
        assertEquals(3, WAKE_REPEATS)
        assertEquals(500L, WAKE_INTERVAL_MS)
        assertTrue(buildMagicPacket("02:11:22:33:44:55").size == 6 + 16 * 6)
    }
}
