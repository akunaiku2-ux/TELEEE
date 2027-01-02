package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.ConnectionStatusUi
import io.github.akunaiku2ux.teleee.core.ConnectionSubstateUi
import io.github.akunaiku2ux.teleee.core.EngineStateStore
import io.github.akunaiku2ux.teleee.core.toUiConnectionStatus
import io.github.akunaiku2ux.teleee.core.toUiConnectionSubstate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.stg_ffi.FfiConnectionStatus
import uniffi.stg_ffi.FfiConnectionSubstate

/**
 * G1.13 (ADR 0156, CORE ADR 0160): pins the FFI -> UI connection
 * mapping (every substate, nulls preserved as unreported) and the
 * atomic store application of the triple.
 */
class ConnectionStatusTest {

    @Test
    fun substateMappingCoversEveryVariant() {
        assertEquals(ConnectionSubstateUi.NOT_CONNECTED, FfiConnectionSubstate.NOT_CONNECTED.toUiConnectionSubstate())
        assertEquals(ConnectionSubstateUi.HANDSHAKING, FfiConnectionSubstate.HANDSHAKING.toUiConnectionSubstate())
        assertEquals(ConnectionSubstateUi.INITIALIZING, FfiConnectionSubstate.INITIALIZING.toUiConnectionSubstate())
        assertEquals(ConnectionSubstateUi.READY, FfiConnectionSubstate.READY.toUiConnectionSubstate())
    }

    @Test
    fun recordMappingPreservesValuesAndNulls() {
        val ready = FfiConnectionStatus(dcId = 2, clockSkewMs = -120L, substate = FfiConnectionSubstate.READY)
        assertEquals(ConnectionStatusUi(2, -120L, ConnectionSubstateUi.READY), ready.toUiConnectionStatus())

        val unreported = FfiConnectionStatus(dcId = null, clockSkewMs = null, substate = FfiConnectionSubstate.NOT_CONNECTED)
        val ui = unreported.toUiConnectionStatus()
        assertNull(ui.dcId)
        assertNull(ui.clockSkewMs)
        assertEquals(ConnectionSubstateUi.NOT_CONNECTED, ui.substate)
    }

    @Test
    fun storeAppliesSnapshotTripleAtomically() {
        val store = EngineStateStore()
        store.setConnectionStatus(ConnectionStatusUi(4, 55L, ConnectionSubstateUi.HANDSHAKING))
        val snap = store.snapshot.value
        assertEquals(4, snap.dcId)
        assertEquals(55L, snap.clockSkewMs)
        assertEquals(ConnectionSubstateUi.HANDSHAKING, snap.connectionSubstate)
    }
}
