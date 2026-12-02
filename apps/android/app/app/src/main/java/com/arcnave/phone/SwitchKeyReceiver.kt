package com.arcnave.phone

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import java.util.concurrent.Executors

/**
 * Sets the VM switch key from the laptop over USB (android/set-switch-key.ps1) in debug builds only (AND-01).
 */
class SwitchKeyReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (!BuildConfig.DEBUG) {
            resultData = "ignored: debug builds only"
            return
        }
        if (intent.action != ACTION_SET_SWITCH) {
            resultData = "ignored: unexpected action"
            return
        }
        val key = intent.getStringExtra("key")?.trim().orEmpty()
        if (key.length < 20) {
            resultData = "ignored: key missing or too short"
            return
        }
        val rawUrl = intent.getStringExtra("url")?.trim()
        val validUrl = rawUrl?.takeIf { isAllowedSwitchUrl(it) }
        val pending = goAsync()
        executor.execute {
            try {
                val prefs = Prefs(context.applicationContext)
                prefs.switchKey = key
                if (validUrl != null) prefs.switchUrl = validUrl
                Log.i("Arcnave", "VM switch key set over adb")
                pending.resultData = "ok"
            } catch (e: Exception) {
                Log.e("Arcnave", "Failed to save VM switch key", e)
                pending.resultData = "error"
            } finally {
                pending.finish()
            }
        }
    }

    private fun isAllowedSwitchUrl(raw: String): Boolean {
        val u = runCatching { Uri.parse(raw) }.getOrNull() ?: return false
        if (u.scheme != "https" || !u.userInfo.isNullOrEmpty()) return false
        val host = u.host?.lowercase() ?: return false
        return host.endsWith(".run.app") || host.endsWith(".cloudfunctions.net")
    }

    companion object {
        const val ACTION_SET_SWITCH = "com.arcnave.phone.SET_SWITCH"
        private val executor = Executors.newSingleThreadExecutor()
    }
}
