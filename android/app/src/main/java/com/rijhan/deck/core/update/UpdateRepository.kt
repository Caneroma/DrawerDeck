package com.rijhan.deck.core.update

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * What the About section and the Settings dot show. [lastManual] is the result of the last check
 * the user started in this session. An automatic check that fails leaves no visible message.
 */
data class UpdateUiState(
    val checking: Boolean = false,
    val lastManual: CheckResult? = null,
    val available: LatestRelease? = null,
)

/**
 * Owns the update check. Runs at most one check at a time. Automatic checks respect the 24 hour
 * window in [shouldAutoCheck]; a manual check always runs and also resets that window.
 */
class UpdateRepository(
    private val store: UpdateStore,
    private val http: ReleaseHttp,
    private val repo: String,
    private val current: AppVersion?,
    private val scope: CoroutineScope,
    private val clock: () -> Long = System::currentTimeMillis,
) {
    private val mutex = Mutex()
    private val _state = MutableStateFlow(UpdateUiState())
    val state: StateFlow<UpdateUiState> = _state

    init {
        scope.launch {
            store.snapshot.collect { snapshot ->
                _state.update { it.copy(available = snapshot.available.takeIf { found -> isUpdateAvailable(current, found) }) }
            }
        }
    }

    /** Called once when the app opens. Does nothing when the last check is recent. */
    suspend fun autoCheckIfDue() {
        val snapshot = store.snapshot.first()
        if (!shouldAutoCheck(snapshot.lastCheckMs, clock())) return
        runCheck(manual = false)
    }

    /** Called from the About button. Always checks. */
    suspend fun checkNow() = runCheck(manual = true)

    private suspend fun runCheck(manual: Boolean) = mutex.withLock {
        val installed = current ?: run {
            if (manual) _state.update { it.copy(lastManual = CheckResult.Failed) }
            return@withLock
        }
        _state.update { it.copy(checking = true) }
        val previous = store.snapshot.first()
        val result = try {
            checkForUpdates(http, repo, installed)
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            CheckResult.Failed
        }
        val available = when (result) {
            is CheckResult.Available -> result.release
            CheckResult.UpToDate -> null
            CheckResult.Failed -> previous.available
        }
        store.save(UpdateSnapshot(lastCheckMs = clock(), available = available))
        _state.update { state ->
            state.copy(
                checking = false,
                lastManual = if (manual) result else state.lastManual,
            )
        }
    }
}
