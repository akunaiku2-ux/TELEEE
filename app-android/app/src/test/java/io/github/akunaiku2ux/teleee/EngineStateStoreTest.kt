package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.EngineSnapshot
import io.github.akunaiku2ux.teleee.core.EngineStateStore
import io.github.akunaiku2ux.teleee.core.EngineUiState
import io.github.akunaiku2ux.teleee.core.SelfCheckUi
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.core.VersionUi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * G4.13: pins the setter semantics of [EngineStateStore], including the
 * G4.9 atomic-`update` contract — concurrent writers on different fields
 * must never lose each other's updates (the read-modify-write race the
 * pre-G4.9 implementation allowed once a second writer exists).
 */
class EngineStateStoreTest {

    private val version = VersionUi(
        coreVersion = "0.0.0-test",
        tlLayer = 1,
        androidTarget = "test",
        rustToolchain = "test",
    )
    private val selfCheck = SelfCheckUi(storage = true, pqc = true, tls = true)

    @Test
    fun freshStoreHasDefaultSnapshot() {
        val store = EngineStateStore()
        assertEquals(EngineSnapshot(), store.snapshot.value)
    }

    @Test
    fun setStateClearsLastError() {
        val store = EngineStateStore()
        store.setError(UiError.Network)
        assertEquals(UiError.Network, store.snapshot.value.lastError)

        store.setState(EngineUiState.READY)

        assertEquals(EngineUiState.READY, store.snapshot.value.state)
        assertNull(store.snapshot.value.lastError)
    }

    @Test
    fun settersPreserveOtherFields() {
        val store = EngineStateStore()
        store.setVersion(version)
        store.setSelfCheck(selfCheck)
        store.setMasterKeyReady(true)
        store.setError(UiError.Network)

        var snap = store.snapshot.value
        assertEquals(version, snap.version)
        assertEquals(selfCheck, snap.selfCheck)
        assertTrue(snap.masterKeyReady)
        assertEquals(UiError.Network, snap.lastError)

        store.clearSelfCheck()
        snap = store.snapshot.value
        assertNull(snap.selfCheck)
        assertEquals(version, snap.version)
        assertTrue(snap.masterKeyReady)
        assertEquals(UiError.Network, snap.lastError)

        store.clearError()
        snap = store.snapshot.value
        assertNull(snap.lastError)
        assertEquals(version, snap.version)
        assertTrue(snap.masterKeyReady)
    }

    @Test
    fun concurrentWritersDoNotLoseFieldUpdates() = runBlocking {
        val store = EngineStateStore()
        val writers = (1..200).map {
            async(Dispatchers.Default) {
                store.setVersion(version)
                store.setSelfCheck(selfCheck)
                store.setMasterKeyReady(true)
                store.setError(UiError.Network)
                store.setState(EngineUiState.READY)
            }
        }
        writers.awaitAll()

        val snap = store.snapshot.value
        // Fields written by every writer must survive the contention:
        // with read-modify-write setters, interleavings could silently
        // drop a sibling field's update (G4.9 regression class).
        assertEquals(version, snap.version)
        assertEquals(selfCheck, snap.selfCheck)
        assertTrue(snap.masterKeyReady)
        assertEquals(EngineUiState.READY, snap.state)
        // lastError intentionally unpinned here: setState clears it, so
        // its final value depends on the last writer interleaving.
    }
}
