package com.arcnave.phone

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Color as AColor
import android.net.Uri
import android.os.Bundle
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.foundation.text.KeyboardOptions
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat

class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels()
    private lateinit var web: WebHost
    private var askStop by mutableStateOf(false)
    /** Page theme from the web UI (setTheme): drives the status/navigation bar colour behind the WebView. */
    private var pageDark by mutableStateOf<Boolean?>(null)
    private var pendingAudioRequest: PermissionRequest? = null

    private val picker = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris: List<Uri> ->
        web.fileCallback?.onReceiveValue(if (uris.isEmpty()) null else uris.toTypedArray())
        web.fileCallback = null
    }

    // UI-05: runtime RECORD_AUDIO permission for WebView voice input
    private val audioPermLauncher = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted: Boolean ->
        val req = pendingAudioRequest
        pendingAudioRequest = null
        if (req != null) {
            if (granted) req.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE)) else req.deny()
        }
    }

    fun requestAudioPermission(request: PermissionRequest) {
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            request.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE))
            return
        }
        pendingAudioRequest?.deny()
        pendingAudioRequest = request
        audioPermLauncher.launch(Manifest.permission.RECORD_AUDIO)
    }

    fun pickFiles(types: Array<String>) = picker.launch(types)
    fun confirmStop() { askStop = true }
    fun setPageTheme(t: String) { pageDark = t.startsWith("dark") }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        web = WebHost(this, vm)
        // UI-68: synchronize native Compose theme with the web page theme override
        setContent { ArcTheme(darkOverride = pageDark) { Root() } }
    }

    override fun onResume() { super.onResume(); vm.refreshAsync() }
    override fun onPause() { super.onPause(); CookieManager.getInstance().flush() }
    override fun onDestroy() { pendingAudioRequest?.deny(); pendingAudioRequest = null; web.destroy(); super.onDestroy() }

    @Composable
    private fun Root() {
        val p = LocalPalette.current
        val dark = pageDark ?: (p == Dark)
        val bg = if (dark) Dark.bg else Light.bg
        val view = androidx.compose.ui.platform.LocalView.current
        LaunchedEffect(dark) {
            WindowCompat.getInsetsController(window, view).apply {
                isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark
            }
        }
        // Every VM state change reaches the page's VM button.
        LaunchedEffect(vm.vmState, vm.switchConfigured) { web.pushVm() }

        Box(Modifier.fillMaxSize().background(bg)) {
            when (vm.screen) {
                Screen.Checking -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Mark(56.dp) }
                Screen.Gate -> GateScreen(vm)
                Screen.Web -> {
                    key(vm.webGeneration) {
                        AndroidView(
                            factory = { web.destroy(); web.create() },
                            modifier = Modifier.fillMaxSize().systemBarsPadding().imePadding(),
                        )
                    }
                    BackHandler(enabled = true) {
                        val wv = web.webView
                        if (wv == null) { finish(); return@BackHandler }
                        // UI-62: let SPA close open drawers/modals/popovers before falling back to WebView history or exit
                        wv.evaluateJavascript(
                            "(function(){ return typeof window.__arcnaveBack === 'function' ? !!window.__arcnaveBack() : false; })()"
                        ) { res ->
                            if (res != "true") {
                                if (wv.canGoBack()) wv.goBack() else finish()
                            }
                        }
                    }
                }
            }
        }
        if (askStop) StopDialog(onDismiss = { askStop = false }, onStop = { askStop = false; vm.vmPower(false) })
    }
}

@Composable
fun Mark(size: Dp) =
    Image(painterResource(R.drawable.mark), contentDescription = "Arcnave", modifier = Modifier.size(size).clip(RoundedCornerShape(size / 5)))

@Composable
fun StopDialog(onDismiss: () -> Unit, onStop: () -> Unit) {
    val p = LocalPalette.current
    AlertDialog(
        onDismissRequest = onDismiss, containerColor = p.bg,
        title = { Text("Stop the VM?") },
        text = { Text("The VM is shared: testers on t1/t2/t3 and any running job lose the model. Chats stay on the VM disk.") },
        confirmButton = { TextButton(onClick = onStop) { Text("Stop the VM", color = p.danger) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel", color = p.muted) } },
    )
}

/** Shown when the Arcnave server does not answer at launch (usually: the VM is off). */
@Composable
fun GateScreen(vm: AppViewModel) {
    val p = LocalPalette.current
    var settings by remember { mutableStateOf(false) }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).systemBarsPadding().padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Mark(56.dp)
        Spacer(Modifier.height(18.dp))
        Text("Arcnave is not answering", style = TextStyle(fontFamily = FontFamily.Serif, fontSize = 26.sp, color = p.text))
        Spacer(Modifier.height(6.dp))
        Text("The model VM is probably off. Turn it on here; the app opens when the model is ready.", color = p.muted, fontSize = 15.sp,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        Spacer(Modifier.height(24.dp))
        VmCard(vm)
        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { vm.check() }, shape = RoundedCornerShape(12.dp)) { Text("Try again", color = p.text) }
            TextButton(onClick = { settings = true }) { Text("Settings", color = p.muted) }
        }
    }
    if (settings) SettingsSheet(vm, onClose = { settings = false })
}

@Composable
fun VmCard(vm: AppViewModel) {
    val p = LocalPalette.current
    val s = vm.vmState
    var confirmStop by remember { mutableStateOf(false) }
    val busy = s.action.isNotEmpty()
    val on = s.status in setOf("RUNNING", "STAGING", "PROVISIONING")
    val dot = when { busy -> Color(0xFFD9A23A); on && s.model == "up" -> p.brand; on -> Color(0xFFD9A23A); else -> p.muted }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).border(0.5.dp, p.line, RoundedCornerShape(16.dp)).background(p.surface).padding(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(10.dp).background(dot, CircleShape)); Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text("Model VM · arcnave-train-v4", color = p.text, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                Text("${s.status.lowercase()} · model ${s.model}", color = p.muted, fontSize = 13.sp)
            }
            IconButton(onClick = { vm.refreshAsync() }) { Icon(Icons.Outlined.Refresh, "Refresh", tint = p.muted) }
        }
        if (s.note.isNotBlank()) { Spacer(Modifier.height(6.dp)); Text(s.note, color = p.text2, fontSize = 13.5.sp) }
        if (busy) { Spacer(Modifier.height(8.dp)); LinearProgressIndicator(Modifier.fillMaxWidth(), color = p.brand, trackColor = p.soft) }
        if (!vm.switchConfigured) {
            Spacer(Modifier.height(8.dp))
            Text("To turn the VM on or off from here, run .\\android\\set-switch-key.ps1 on the laptop with the phone plugged in (or add the key in Settings).",
                color = p.muted, fontSize = 13.sp)
        } else {
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Button(
                    onClick = { vm.vmPower(true) }, enabled = !busy && !on, modifier = Modifier.weight(1f).height(46.dp),
                    shape = RoundedCornerShape(12.dp), colors = ButtonDefaults.buttonColors(containerColor = p.brand, contentColor = p.onBrand),
                ) { Icon(Icons.Filled.PowerSettingsNew, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text("Turn on") }
                OutlinedButton(
                    onClick = { confirmStop = true }, enabled = !busy && on, modifier = Modifier.weight(1f).height(46.dp),
                    shape = RoundedCornerShape(12.dp),
                ) { Text("Turn off", color = if (!busy && on) p.danger else p.muted) }
            }
            Spacer(Modifier.height(8.dp))
            Text("Spot VM, about \$1.68 an hour while on. The model is ready about 5 minutes after it starts.", color = p.muted, fontSize = 12.5.sp)
        }
    }
    if (confirmStop) StopDialog(onDismiss = { confirmStop = false }, onStop = { confirmStop = false; vm.vmPower(false) })
}

@Composable
fun Field(v: String, onChange: (String) -> Unit, label: String, password: Boolean = false) {
    val p = LocalPalette.current
    OutlinedTextField(
        value = v, onValueChange = onChange, label = { Text(label) }, singleLine = true,
        visualTransformation = if (password) PasswordVisualTransformation() else VisualTransformation.None,
        // Password type: the keyboard does not learn or suggest what is typed.
        keyboardOptions = if (password) KeyboardOptions(keyboardType = KeyboardType.Password) else KeyboardOptions.Default,
        modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(12.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = p.brand, unfocusedBorderColor = p.line, focusedLabelColor = p.brand,
            unfocusedLabelColor = p.muted,
            unfocusedContainerColor = p.surface, focusedContainerColor = p.surface,
        ),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsSheet(vm: AppViewModel, onClose: () -> Unit) {
    val p = LocalPalette.current
    var server by remember { mutableStateOf(vm.prefs.serverUrl) }
    var sUrl by remember { mutableStateOf(vm.prefs.switchUrl) }
    var sKey by remember { mutableStateOf("") }
    ModalBottomSheet(onDismissRequest = onClose, containerColor = p.bg) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 28.dp).imePadding(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Settings", style = TextStyle(fontFamily = FontFamily.Serif, fontSize = 24.sp, color = p.text))
            Field(server, { server = it }, "Arcnave server")
            Field(sUrl, { sUrl = it }, "VM switch link (Cloud Run)")
            Field(sKey, { sKey = it }, if (vm.prefs.switchKey.isBlank()) "VM switch key" else "VM switch key (saved; type to replace)", password = true)
            Button(
                onClick = { vm.saveSettings(server.trim(), sUrl, sKey); onClose() }, modifier = Modifier.fillMaxWidth().height(48.dp),
                shape = RoundedCornerShape(12.dp), colors = ButtonDefaults.buttonColors(containerColor = p.text, contentColor = p.bg),
            ) { Text("Save") }
            Text("Keys stay on this phone (Android Keystore). The app talks only to the server and the switch above.", color = p.muted, fontSize = 12.5.sp)
        }
    }
}
