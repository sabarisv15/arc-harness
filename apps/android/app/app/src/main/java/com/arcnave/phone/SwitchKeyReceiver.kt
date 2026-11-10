package com.arcnave.phone

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/**
 * Sets the VM switch key from the laptop over USB (android/set-switch-key.ps1), so the owner does not have to type
 * a 43-character key on the phone. The manifest guards it with android.permission.DUMP, which only the adb shell
 * holds (Android docs, "Restricting broadcasts with permissions"): other apps on the phone cannot call it.
 */
class SwitchKeyReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val key = intent.getStringExtra("key")?.trim().orEmpty()
        if (key.length < 20) { resultData = "ignored: key missing or too short"; return }
        val prefs = Prefs(context)
        prefs.switchKey = key
        intent.getStringExtra("url")?.takeIf { it.startsWith("https://") }?.let { prefs.switchUrl = it }
        Log.i("Arcnave", "VM switch key set over adb")
        resultData = "ok"
    }
}
