package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Immutable engine snapshot consumed by the UI (BAB 21.1). */
data class EngineSnapshot(
    val state: EngineUiState = EngineUiState.UNKNOWN,
    val version: VersionUi? = null,
    val selfCheck: SelfCheckUi? = null,
    val lastError: UiError? = null,
    val masterKeyReady: Boolean = false,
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
        _snapshot.value = _snapshot.value.copy(state = state, lastError = null)
    }

    fun setVersion(version: VersionUi) {
        _snapshot.value = _snapshot.value.copy(version = version)
    }

    fun setSelfCheck(report: SelfCheckUi) {
        _snapshot.value = _snapshot.value.copy(selfCheck = report)
    }

    /** Back to "not run" — used after an engine restart. */
    fun clearSelfCheck() {
        _snapshot.value = _snapshot.value.copy(selfCheck = null)
    }

    fun setMasterKeyReady(ready: Boolean) {
        _snapshot.value = _snapshot.value.copy(masterKeyReady = ready)
    }

    fun setError(error: UiError) {
        _snapshot.value = _snapshot.value.copy(lastError = error)
    }

    fun clearError() {
        _snapshot.value = _snapshot.value.copy(lastError = null)
    }
}
