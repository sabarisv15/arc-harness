package com.arcnave.phone

import android.annotation.SuppressLint
import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject
import java.io.IOException

/**
 * Serves the bundled web UI (assets/web = repo web/) on the server's own origin, the way the Windows app serves its own
 * copy and sends only /api/... to the VM (desktop/serve.cjs). Same origin, so the session cookie, POSTs and the SSE
 * stream go to the VM untouched. Method: Android's WebViewAssetLoader with a custom domain ("Load in-app content").
 */
class WebAssets(private val context: Context) : WebViewAssetLoader.PathHandler {
    override fun handle(path: String): WebResourceResponse? {
        if (path.startsWith("api/")) return null                 // the VM bridge
        val rel = if (path.isEmpty() || path.endsWith("/")) path + "index.html" else path
        if (rel.contains("..")) return null
        return try {
            val stream = context.assets.open("web/$rel")
            val headers = mutableMapOf(
                "Cache-Control" to "no-cache",
                "X-Content-Type-Options" to "nosniff",
            )
            // SEC-32: enforce CSP on bundled HTML entrypoints
            if (rel.endsWith(".html", ignoreCase = true)) {
                headers["Content-Security-Policy"] =
                    "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval' blob:; " +
                    "style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; " +
                    "connect-src 'self'; frame-src 'self' blob: data:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'"
            }
            WebResourceResponse(mime(rel), if (mime(rel).startsWith("text/") || rel.endsWith(".js")) "utf-8" else null, stream)
                .apply { responseHeaders = headers }
        } catch (e: IOException) { null }                        // not bundled: let the VM answer
    }

    private fun mime(p: String) = when (p.substringAfterLast('.', "").lowercase()) {
        "html" -> "text/html"; "js", "mjs" -> "text/javascript"; "css" -> "text/css"; "json" -> "application/json"
        "svg" -> "image/svg+xml"; "png" -> "image/png"; "jpg", "jpeg" -> "image/jpeg"; "ico" -> "image/x-icon"
        "woff2" -> "font/woff2"; "woff" -> "font/woff"; "ttf" -> "font/ttf"; "txt" -> "text/plain"
        else -> "application/octet-stream"
    }
}

/**
 * window.arcnaveDesktop for the web UI (same shape as desktop/preload.cjs, platform 'android', VM switch only).
 * Talks to the app over a WebMessageListener limited to the app's own origin: sandboxed picture iframes (opaque origin)
 * never get it, so model-made pictures cannot start or stop the VM (Android docs prefer this over addJavascriptInterface).
 */
private const val SHIM = """
(function () {
  if (window.arcnaveDesktop || !window.ArcnaveAndroid) return;
  var A = window.ArcnaveAndroid, subs = [], waiting = [];
  A.onmessage = function (e) {
    var m; try { m = JSON.parse(e.data); } catch (x) { return; }
    if (m.kind === 'vm') {
      var w = waiting; waiting = [];
      w.forEach(function (r) { r(m.state); });
      subs.forEach(function (f) { try { f(m.state); } catch (x) {} });
    }
  };
  function send(o) { A.postMessage(JSON.stringify(o)); }
  window.arcnaveDesktop = {
    platform: 'android',
    setTheme: function (t) { send({ cmd: 'theme', value: String(t) }); },
    vm: {
      status: function () { return new Promise(function (r) { waiting.push(r); send({ cmd: 'vm-status' }); }); },
      start: function () { send({ cmd: 'vm-start' }); return Promise.resolve(); },
      stop: function (mode) { send({ cmd: 'vm-stop', mode: String(mode || 'vm') }); return Promise.resolve(); },
      onState: function (cb) { subs.push(cb); return function () { subs = subs.filter(function (x) { return x !== cb; }); }; }
    }
  };
})();
"""

class WebHost(
    private val activity: MainActivity,
    private val vm: AppViewModel,
) {
    var webView: WebView? = null; private set
    private var proxy: JavaScriptReplyProxy? = null
    var fileCallback: ValueCallback<Array<Uri>>? = null

    @SuppressLint("SetJavaScriptEnabled")
    fun create(): WebView {
        val host = Uri.parse(vm.prefs.serverUrl).host ?: "owner.136-65-120-219.sslip.io"
        val origin = "https://$host"
        val loader = WebViewAssetLoader.Builder().setDomain(host).setHttpAllowed(false)
            .addPathHandler("/", WebAssets(activity)).build()
        val wv = WebView(activity)
        // MATCH_PARENT, not the AndroidView default WRAP_CONTENT: a wrap-content WebView resolves vh/dvh to 0, so every
        // full-height part of the web UI collapsed (measured 2026-11-07 over DevTools: 100vh -> 0px, sign-in 549/839 px).
        wv.layoutParams = android.view.ViewGroup.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.MATCH_PARENT)
        // Paper colour where the page is short. Not TRANSPARENT: on the owner's Vivo V2503 that rendered black (2026-11-07).
        val night = (activity.resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK) == android.content.res.Configuration.UI_MODE_NIGHT_YES
        wv.setBackgroundColor(if (night) 0xFF262624.toInt() else 0xFFFAF9F5.toInt())
        wv.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            textZoom = 100
            setSupportZoom(false)
            setSupportMultipleWindows(false)          // target=_blank loads here, then shouldOverrideUrlLoading routes it
            userAgentString = "$userAgentString ArcnaveAndroid/0.2"
        }
        CookieManager.getInstance().setAcceptCookie(true)
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, false)

        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(wv, "ArcnaveAndroid", setOf(origin)) { _, message, _, isMainFrame, reply ->
                if (!isMainFrame) return@addWebMessageListener
                proxy = reply
                onMessage(message)
            }
        }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            WebViewCompat.addDocumentStartJavaScript(wv, SHIM, setOf(origin))
        }

        if (BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)   // chrome://inspect from the laptop
        wv.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView, url: String) {
                if (BuildConfig.DEBUG) view.evaluateJavascript(
                    "(function(){var r=document.getElementById('root'),l=document.querySelector('.login');return JSON.stringify({vh:innerHeight,vw:innerWidth,html:document.documentElement.clientHeight,body:document.body.clientHeight,root:r&&r.clientHeight,login:l&&l.clientHeight,bg:getComputedStyle(document.body).backgroundColor,htmlbg:getComputedStyle(document.documentElement).backgroundColor})})()"
                ) { android.util.Log.i("ArcnaveWeb", "layout $it") }
            }
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? =
                loader.shouldInterceptRequest(request.url).also {
                    if (BuildConfig.DEBUG) {
                        android.util.Log.d("ArcnaveWeb", "${request.method} ${request.url.path} -> ${if (it == null) "network" else "bundled " + it.mimeType}")
                    }
                }

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val u = request.url
                // SEC-32 / AND-02: never allow data: main-frame navigations
                if (u.scheme == "data" && request.isForMainFrame) return true
                if (u.scheme == "about" || u.scheme == "data" || u.scheme == "blob") return false
                if (u.host == host && u.scheme == "https" && u.userInfo.isNullOrEmpty()) return false
                // UI-63: route tel: links to the Android dialer
                if (request.isForMainFrame && u.scheme == "tel") {
                    runCatching { activity.startActivity(Intent(Intent.ACTION_DIAL, u)) }
                    return true
                }
                // Same rule as desktop/main.cjs will-frame-navigate: a frame may not load other sites; the main page
                // opens outside links in the phone's browser.
                if (request.isForMainFrame && (u.scheme == "https" || u.scheme == "http" || u.scheme == "mailto")) {
                    runCatching { activity.startActivity(Intent(Intent.ACTION_VIEW, u)) }
                }
                return true
            }
        }
        wv.webChromeClient = object : WebChromeClient() {
            override fun onConsoleMessage(m: android.webkit.ConsoleMessage): Boolean {
                if (BuildConfig.DEBUG) {
                    android.util.Log.i("ArcnaveWeb", "${m.messageLevel()} ${m.sourceId()?.substringAfterLast('/')}:${m.lineNumber()} ${m.message()}")
                }
                return true
            }
            // UI-05: grant WebView microphone access for voice input on the app's own origin
            override fun onPermissionRequest(request: PermissionRequest) {
                val reqOrigin = request.origin
                val sameOrigin = reqOrigin?.scheme == "https" && reqOrigin.host == host
                if (sameOrigin && PermissionRequest.RESOURCE_AUDIO_CAPTURE in request.resources) {
                    activity.runOnUiThread { activity.requestAudioPermission(request) }
                } else {
                    request.deny()
                }
            }
            override fun onShowFileChooser(view: WebView, callback: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
                fileCallback?.onReceiveValue(null)
                fileCallback = callback
                val types = params.acceptTypes.filter { it.isNotBlank() }.flatMap { it.split(',') }.map { it.trim() }
                    .map { if (it.startsWith(".")) android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(it.drop(1)) ?: "*/*" else it }
                // UI-63: if picker launch fails, resolve callback with null so file input does not wedge
                return runCatching {
                    activity.pickFiles(if (types.isEmpty()) arrayOf("*/*") else types.toTypedArray())
                    true
                }.getOrElse {
                    fileCallback?.onReceiveValue(null)
                    fileCallback = null
                    false
                }
            }
        }
        wv.setDownloadListener { url, ua, cd, mime, _ ->
            // UI-63: support blob: Markdown/text exports via the Android share sheet
            if (url.startsWith("blob:")) {
                val name = URLUtil.guessFileName(url, cd, mime).ifBlank { "export.md" }
                val safeUrl = JSONObject.quote(url)
                val safeName = JSONObject.quote(name)
                val safeMime = JSONObject.quote(mime.ifBlank { "text/plain" })
                wv.evaluateJavascript(
                    "(function(){fetch($safeUrl).then(function(r){return r.text();}).then(function(t){" +
                    "if(window.ArcnaveAndroid){window.ArcnaveAndroid.postMessage(JSON.stringify({cmd:'share-text',filename:$safeName,mime:$safeMime,text:t}));}" +
                    "}).catch(function(){});})()",
                    null,
                )
                return@setDownloadListener
            }
            val parsed = runCatching { Uri.parse(url) }.getOrNull()
            // SEC-32: only attach session cookies and download from the configured HTTPS app host
            if (parsed == null || parsed.scheme != "https" || parsed.host != host) {
                Toast.makeText(activity, "Downloads are only allowed from the configured Arcnave server.", Toast.LENGTH_SHORT).show()
                return@setDownloadListener
            }
            val name = URLUtil.guessFileName(url, cd, mime)
            val req = DownloadManager.Request(parsed)
                .addRequestHeader("Cookie", CookieManager.getInstance().getCookie(url) ?: "")
                .addRequestHeader("User-Agent", ua)
                .setMimeType(mime)
                .setTitle(name)
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
            (activity.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager).enqueue(req)
            Toast.makeText(activity, "Downloading $name", Toast.LENGTH_SHORT).show()
        }
        wv.loadUrl("$origin/harness/")
        webView = wv
        return wv
    }

    private fun onMessage(message: WebMessageCompat) {
        val o = runCatching { JSONObject(message.data ?: "") }.getOrNull() ?: return
        when (o.optString("cmd")) {
            "vm-status" -> { pushVm(); vm.refreshAsync() }
            "vm-start" -> vm.vmPower(true)
            "vm-stop" -> if (o.optString("mode") == "vm") activity.confirmStop()
            "theme" -> activity.setPageTheme(o.optString("value"))
            "share-text" -> {
                val text = o.optString("text")
                if (text.isNotBlank()) {
                    val subject = o.optString("filename").ifBlank { "Arcnave export" }
                    val intent = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_SUBJECT, subject)
                        putExtra(Intent.EXTRA_TEXT, text)
                    }
                    activity.runOnUiThread {
                        runCatching { activity.startActivity(Intent.createChooser(intent, subject)) }
                    }
                }
            }
        }
    }

    /** Send the current VM state to the page's VM button. */
    fun pushVm() {
        val p = proxy ?: return
        runCatching { p.postMessage(JSONObject().put("kind", "vm").put("state", vm.webVmState()).toString()) }
    }

    fun destroy() { webView?.destroy(); webView = null; proxy = null }
}
