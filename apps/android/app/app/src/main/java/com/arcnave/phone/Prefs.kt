package com.arcnave.phone

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey

/** Settings kept on the phone, encrypted with the Android Keystore (the switch key and session cookie live here). */
class Prefs(context: Context) {
    private val sp: SharedPreferences = EncryptedSharedPreferences.create(
        context,
        "arcnave_prefs",
        MasterKey.Builder(context).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build(),
        EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
        EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
    )

    var serverUrl: String
        get() = sp.getString("server", DEFAULT_SERVER)!!
        set(v) = sp.edit().putString("server", v.trimEnd('/')).apply()
    var switchUrl: String
        get() = sp.getString("switch_url", DEFAULT_SWITCH)!!
        set(v) = sp.edit().putString("switch_url", v.trim()).apply()
    var switchKey: String
        get() = sp.getString("switch_key", "")!!
        set(v) = sp.edit().putString("switch_key", v.trim()).apply()
    var cookies: String
        get() = sp.getString("cookies", "")!!
        set(v) = sp.edit().putString("cookies", v).apply()
    var mode: String
        get() = sp.getString("mode", "think")!!
        set(v) = sp.edit().putString("mode", v).apply()
    var userName: String
        get() = sp.getString("user", "")!!
        set(v) = sp.edit().putString("user", v).apply()

    companion object {
        /** The owner's bridge on the VM (arc-bridge0, :8910) behind Caddy (static IP arcnave-model-ip); testers use t1-t3. */
        const val DEFAULT_SERVER = "https://owner.136-65-120-219.sslip.io"
        /** Cloud Run VM switch (android/vm-switch, deployed 2026-11-07). Not secret: every call needs the key. */
        const val DEFAULT_SWITCH = "https://arcnave-vm-switch-x2ubq4p7da-uc.a.run.app"
    }
}
