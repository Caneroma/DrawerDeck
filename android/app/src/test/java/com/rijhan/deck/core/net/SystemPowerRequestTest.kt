package com.rijhan.deck.core.net

import com.rijhan.deck.proto.PowerAction
import com.rijhan.deck.proto.Request
import org.junit.Assert.assertEquals
import org.junit.Test

class SystemPowerRequestTest {
    @Test
    fun systemPowerRequestMapsEachActionToTheWireRequest() {
        val actions = listOf(
            PowerAction.POWER_ACTION_POWER_OFF,
            PowerAction.POWER_ACTION_SUSPEND,
            PowerAction.POWER_ACTION_RESTART,
        )
        for (action in actions) {
            val request = systemPowerRequest(id = 42L, action = action)

            assertEquals(42L, request.id)
            assertEquals(Request.BodyCase.SYSTEM_POWER, request.bodyCase)
            assertEquals(action, request.systemPower.action)

            val parsed = Request.parseFrom(request.toByteArray())
            assertEquals(request, parsed)
        }
    }
}
