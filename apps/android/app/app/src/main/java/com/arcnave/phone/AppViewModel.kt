package com.arcnave.phone

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject

/** VM power state as the app shows it. `status` = Compute Engine status; `model` = the bridge /api/health answer. */
data class VmState(val status: String = "?", val model: String = "?", val note: String = "", val action: String = "")

enum class Screen { Checking, Gate, Web }

/**
 * The app is the web UI (the same web/ files as the Windows app) in a WebView, plus the VM switch. When the Arcnave
 * server does not answer at launch (VM off), a native gate screen offers Turn on; the web UI opens once it answers.
 */
class AppViewModel(app: Application) : AndroidViewModel(app) {
    val prefs = Prefs(app)
    private val api = Api(prefs)
    private val switch = VmSwitch(prefs)

    var screen by mutableStateOf(Screen.Checking)
    var vmState by mutableStateOf(VmState())
    var switchConfigured by mutableStateOf(switch.configured)
    /** Bumped when the server changes, so the WebView reloads on the new origin. */
    var webGeneration by mutableStateOf(0)

    private var pollJob: Job? = null

    init { check() }

    /** Launch check: server answers -> web UI, else the gate. */
    fun check() = viewModelScope.launch {
        if (screen != Screen.Web) screen = Screen.Checking
        val up = refresh()
        if (screen != Screen.Web) screen = if (up) Screen.Web else Screen.Gate
    }

    /** Refresh VM + model state. Returns true when the bridge answers (the web UI can load). */
    suspend fun refresh(): Boolean {
        switchConfigured = switch.configured
        var reachable = false
        val model = try { api.health().str("model").also { reachable = true } ?: "?" } catch (e: Exception) { "down" }
        var st = vmState.copy(model = model)
        if (switch.configured) {
            try { st = st.copy(status = switch.call("status").str("status") ?: "?", note = if (st.action.isEmpty()) "" else st.note) }
            catch (e: Exception) { st = st.copy(note = "Switch: ${e.message}") }
        } else if (model == "up") st = st.copy(status = "RUNNING")
        vmState = st
        return reachable
    }

    fun refreshAsync() = viewModelScope.launch { refresh() }

    fun vmPower(on: Boolean) = viewModelScope.launch {
        if (!switch.configured) { vmState = vmState.copy(note = "Add the VM switch key first (Settings)."); return@launch }
        vmState = vmState.copy(action = if (on) "start" else "stop", note = if (on) "Starting the VM…" else "Stopping the VM…")
        try {
            val o = switch.call(if (on) "start" else "stop")
            vmState = vmState.copy(status = o.str("status") ?: "?", note = o.str("note") ?: vmState.note)
            poll(on)
        } catch (e: Exception) {
            vmState = vmState.copy(action = "", note = "Failed: ${e.message}")
        }
    }

    /** After start: VM RUNNING, then the model answers (~5 min after boot). After stop: TERMINATED. */
    private fun poll(on: Boolean) {
        pollJob?.cancel()
        pollJob = viewModelScope.launch {
            val until = System.currentTimeMillis() + 15 * 60_000
            while (isActive && System.currentTimeMillis() < until) {
                delay(8000)
                val reachable = refresh()
                val st = vmState.status
                if (on) {
                    vmState = vmState.copy(note = when {
                        st != "RUNNING" -> "VM: ${st.lowercase()}…"
                        vmState.model != "up" -> "VM is on. Loading the model (about 5 minutes)…"
                        else -> "Ready"
                    })
                    if (st == "RUNNING" && vmState.model == "up") {
                        vmState = vmState.copy(action = "")
                        if (reachable && screen != Screen.Web) screen = Screen.Web
                        return@launch
                    }
                } else {
                    vmState = vmState.copy(note = "VM: ${st.lowercase()}…")
                    if (st == "TERMINATED" || st == "STOPPED") {
                        vmState = vmState.copy(action = "", note = "VM is off")
                        // AND-04: return to Gate instead of leaving a dead WebView
                        if (screen == Screen.Web) screen = Screen.Gate
                        return@launch
                    }
                }
            }
            vmState = vmState.copy(action = "")
        }
    }

    /** The state the web UI's VM button reads (same shape as desktop/vm.cjs: none|off|starting|on|stopping|error). */
    fun webVmState(): JSONObject {
        val s = vmState
        val state = when {
            !switchConfigured -> if (s.model == "up") "none" else "error"
            s.action == "start" -> "starting"
            s.action == "stop" -> "stopping"
            s.status == "RUNNING" && s.model == "up" -> "on"
            s.status in setOf("RUNNING", "STAGING", "PROVISIONING") -> "starting"
            s.status == "STOPPING" -> "stopping"
            s.status in setOf("TERMINATED", "STOPPED", "SUSPENDED") -> "off"
            s.model == "up" -> "on"
            else -> "error"
        }
        return JSONObject().put("state", state).put("step", s.note)
    }

    fun saveSettings(server: String, switchUrl: String, switchKey: String) {
        val cleanServer = server.trim().trimEnd('/')
        val cleanSwitch = switchUrl.trim()
        val serverValid = cleanServer.startsWith("https://") && runCatching { android.net.Uri.parse(cleanServer).host }.getOrNull()?.isNotBlank() == true
        val switchValid = cleanSwitch.isEmpty() || (cleanSwitch.startsWith("https://") && runCatching { android.net.Uri.parse(cleanSwitch).host }.getOrNull()?.isNotBlank() == true)
        if (!serverValid) {
            vmState = vmState.copy(note = "Server URL must be a valid https:// address.")
            return
        }
        if (!switchValid) {
            vmState = vmState.copy(note = "VM switch URL must be a valid https:// address.")
            return
        }
        val changed = cleanServer != prefs.serverUrl
        prefs.serverUrl = cleanServer; prefs.switchUrl = cleanSwitch
        if (switchKey.isNotBlank()) prefs.switchKey = switchKey.trim()
        switchConfigured = switch.configured
        if (changed) { webGeneration++; screen = Screen.Checking; check() } else refreshAsync()
    }
}
