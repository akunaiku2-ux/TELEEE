package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** Immutable engine snapshot consumed by the UI (BAB 21.1). */
data class EngineSnapshot(
    val state: EngineUiState = EngineUiState.UNKNOWN,
    val version: VersionUi? = null,
    val selfCheck: SelfCheckUi? = null,
    val lastError: UiError? = null,
    val masterKeyReady: Boolean = false,
    /**
     * Connected DC id for the Lab header (BAB 8.4, G1.5). Null until the
     * engine contract exposes it — the UI then honestly shows
     * "not reported by this build" instead of inventing a value.
     */
    val dcId: Int? = null,
    /** Server-clock skew in ms (SNTP vs server, BAB 8.4); null = unreported. */
    val clockSkewMs: Long? = null,
    /** Connection substate (BAB 8.4, G1.13 / ADR 0160); defaults honest. */
    val connectionSubstate: ConnectionSubstateUi = ConnectionSubstateUi.NOT_CONNECTED,
)

/**
 * Single owner of engine lifecycle state. The UniFFI event listener will
 * write here as well once the contract exposes events (0.3.0+); screens also
 * re-query current state on entry so a missed event cannot strand the UI.
 */
class EngineStateStore {
    private val _snapshot = MutableStateFlow(EngineSnapshot())
    val snapshot: StateFlow<EngineSnapshot> = _snapshot.asStateFlow()

    fun setState(state: EngineUiState) {
        _snapshot.update { it.copy(state = state, lastError = null) }
    }

    fun setVersion(version: VersionUi) {
        _snapshot.update { it.copy(version = version) }
    }

    /**
     * Applies a full Lab connection snapshot atomically (G1.13):
     * dc/skew/substate move together so the header never shows a
     * half-old, half-new combination.
     */
    fun setConnectionStatus(status: ConnectionStatusUi) {
        _snapshot.update {
            it.copy(
                dcId = status.dcId,
                clockSkewMs = status.clockSkewMs,
                connectionSubstate = status.substate,
            )
        }
    }

    fun setSelfCheck(report: SelfCheckUi) {
        _snapshot.update { it.copy(selfCheck = report) }
    }

    /** Back to "not run" — used after an engine restart. */
    fun clearSelfCheck() {
        _snapshot.update { it.copy(selfCheck = null) }
    }

    fun setMasterKeyReady(ready: Boolean) {
        _snapshot.update { it.copy(masterKeyReady = ready) }
    }

    fun setError(error: UiError) {
        _snapshot.update { it.copy(lastError = error) }
    }

    fun clearError() {
        _snapshot.update { it.copy(lastError = null) }
    }
}
