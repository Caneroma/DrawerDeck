package com.rijhan.deck.ui.pages.system

import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.proto.PowerAction
import com.rijhan.deck.proto.Scope
import com.rijhan.deck.ui.components.StateCopy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PowerSectionTest {
    private fun host(scopes: List<Scope>): PairedHost = PairedHost(
        hostId = "host-1",
        hostName = "Test PC",
        fingerprintHex = "a".repeat(64),
        addresses = listOf("192.168.1.10:47653"),
        deviceId = "device-1",
        deviceName = "Test Phone",
        grantedScopeNumbers = scopes.map { it.number },
    )

    private val withoutPower = listOf(
        Scope.SCOPE_USAGE_READ,
        Scope.SCOPE_SYSTEM_READ,
        Scope.SCOPE_MACROS_READ,
        Scope.SCOPE_MACROS_RUN,
        Scope.SCOPE_INPUT_CONTROL,
    )

    @Test
    fun sectionIsHiddenWithoutAPairedHost() {
        val state = powerSectionState(host = null, ready = true)

        assertFalse(state.visible)
        assertFalse(state.enabled)
        assertFalse(state.showGrantHint)
    }

    @Test
    fun sectionIsDisabledWithTheHintWithoutScopeSix() {
        val state = powerSectionState(host = host(withoutPower), ready = true)

        assertTrue(state.visible)
        assertFalse(state.enabled)
        assertTrue(state.showGrantHint)
        assertEquals(
            "Turn on power controls for this phone on the PC to use them here.",
            StateCopy.powerHint,
        )
    }

    @Test
    fun sectionIsEnabledWithScopeSixWhileConnected() {
        val granted = host(withoutPower + Scope.SCOPE_SYSTEM_POWER)
        val state = powerSectionState(host = granted, ready = true)

        assertTrue(state.visible)
        assertTrue(state.enabled)
        assertFalse(state.showGrantHint)
    }

    @Test
    fun grantedSectionStaysDisabledWithoutAConnection() {
        val granted = host(withoutPower + Scope.SCOPE_SYSTEM_POWER)
        val state = powerSectionState(host = granted, ready = false)

        assertTrue(state.visible)
        assertFalse(state.enabled)
        assertFalse(state.showGrantHint)
    }

    @Test
    fun powerActionsAreInDisplayOrder() {
        assertEquals(
            listOf("Power off", "Sleep", "Restart"),
            powerActions.map { powerLabel(it) },
        )
    }

    @Test
    fun everyPowerActionHasItsOwnConfirmSheet() {
        val titles = mutableListOf<String>()
        for ((action, expectedTitle, expectedConfirm) in listOf(
            Triple(PowerAction.POWER_ACTION_POWER_OFF, "Power off this PC?", "Power off"),
            Triple(PowerAction.POWER_ACTION_SUSPEND, "Sleep this PC?", "Sleep"),
            Triple(PowerAction.POWER_ACTION_RESTART, "Restart this PC?", "Restart"),
        )) {
            val copy = powerConfirmCopy(action)
            assertNotNull("no confirm sheet for $action", copy)
            assertEquals(expectedTitle, copy!!.title)
            assertEquals(expectedConfirm, copy.confirm)
            assertTrue("blank body for $action", copy.body.isNotBlank())
            assertTrue("body must end with a period: '${copy.body}'", copy.body.endsWith("."))
            titles += copy.title
        }
        assertEquals("each action needs its own title", titles.size, titles.distinct().size)
    }

    @Test
    fun unspecifiedActionNeverOpensASheet() {
        assertNull(powerConfirmCopy(PowerAction.POWER_ACTION_UNSPECIFIED))

        val sheet = PowerSheet().open(PowerAction.POWER_ACTION_UNSPECIFIED)

        assertNull(sheet.pending)
        assertNull(sheet.confirm())
    }

    @Test
    fun sheetSendsOnlyTheConfirmedAction() {
        assertNull(PowerSheet().confirm())

        for (action in powerActions) {
            val open = PowerSheet().open(action)
            assertEquals(action, open.pending)
            assertEquals(action, open.confirm())
            assertNull(open.dismiss().confirm())
        }
    }

    @Test
    fun powerCopyHasNoExclamationMarksOrDashes() {
        val texts = buildList {
            add(StateCopy.powerHint)
            addAll(powerActions.map { powerLabel(it) })
            powerActions.forEach { action ->
                val copy = powerConfirmCopy(action) ?: return@forEach
                add(copy.title)
                add(copy.body)
                add(copy.confirm)
            }
        }
        texts.forEach { text ->
            assertTrue("blank copy", text.isNotBlank())
            assertFalse("exclamation in '$text'", text.contains('!'))
            assertFalse("em dash in '$text'", text.contains('\u2014'))
            assertFalse("en dash in '$text'", text.contains('\u2013'))
        }
    }
}
