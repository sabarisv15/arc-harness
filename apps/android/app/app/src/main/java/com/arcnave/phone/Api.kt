package com.arcnave.phone

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import okhttp3.Cookie
import okhttp3.CookieJar
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.util.concurrent.TimeUnit

class ApiError(val status: Int, val code: String, message: String) : Exception(message)

fun JsonObject.str(k: String): String? = (this[k] as? JsonPrimitive)?.contentOrNull
fun JsonObject.bool(k: String): Boolean = (this[k] as? JsonPrimitive)?.booleanOrNull ?: false
fun JsonObject.long(k: String): Long = (this[k] as? JsonPrimitive)?.longOrNull ?: 0L
fun JsonObject.arr(k: String): JsonArray = (this[k] as? JsonArray) ?: JsonArray(emptyList())
fun JsonObject.obj(k: String): JsonObject? = this[k] as? JsonObject

/**
 * Client for the harness bridge (contract read from D:\arcnave-local\bridge\harness_bridge.py and web/harness/js/api.js):
 * cookie `arc_session`, `X-CSRF-Token` on every non-GET, runs stream as SSE from a POST.
 */
class Api(private val prefs: Prefs) {
    private val json = Json { ignoreUnknownKeys = true }
    private val jsonType = "application/json".toMediaType()
    var csrf: String = ""

    private val jar = object : CookieJar {
        override fun saveFromResponse(url: HttpUrl, cookies: List<Cookie>) {
            val keep = load().filter { c -> cookies.none { it.name == c.name } } + cookies.filter { it.expiresAt > System.currentTimeMillis() }
            prefs.cookies = keep.joinToString("\n") { it.toString() }
        }
        override fun loadForRequest(url: HttpUrl): List<Cookie> = load().filter { it.matches(url) }
        private fun load(): List<Cookie> {
            val base = prefs.serverUrl.toHttpUrlOrNullSafe() ?: return emptyList()
            return prefs.cookies.lines().filter { it.isNotBlank() }.mapNotNull { Cookie.parse(base, it) }
        }
    }

    private val http = OkHttpClient.Builder()
        .cookieJar(jar)
        .connectTimeout(6, TimeUnit.SECONDS) // VM off = no answer at all; fail fast so the VM switch shows
        .readTimeout(60, TimeUnit.SECONDS) // the bridge pings every 15 s; the browser gives up after 45 s
        .build()

    private fun url(path: String) = prefs.serverUrl + path

    private fun req(path: String, method: String = "GET", body: JsonElement? = null): Request {
        val b = Request.Builder().url(url(path))
        if (method != "GET") {
            b.header("X-CSRF-Token", csrf)
            b.method(method, (body?.toString() ?: "{}").toRequestBody(jsonType))
        }
        return b.build()
    }

    private fun check(r: Response): String {
        val text = r.body?.string() ?: ""
        if (!r.isSuccessful) {
            val o = runCatching { json.parseToJsonElement(text).jsonObject }.getOrNull()
            throw ApiError(r.code, o?.str("code") ?: "HTTP", o?.str("message") ?: "HTTP ${r.code}")
        }
        return text
    }

    private suspend fun call(path: String, method: String = "GET", body: JsonElement? = null): JsonObject =
        withContext(Dispatchers.IO) {
            http.newCall(req(path, method, body)).execute().use { r ->
                val t = check(r)
                if (t.isBlank()) JsonObject(emptyMap()) else json.parseToJsonElement(t).jsonObject
            }
        }

    suspend fun health(): JsonObject = call("/api/health")

    suspend fun me(): JsonObject = call("/api/me").also { csrf = it.str("csrf") ?: "" }

    suspend fun login(login: String, password: String): JsonObject {
        val o = call("/api/auth/login", "POST", buildJsonObject { put("login", login); put("password", password) })
        csrf = o.str("csrf") ?: ""
        return o
    }

    suspend fun logout() { runCatching { call("/api/auth/logout", "POST") }; prefs.cookies = "" }

    suspend fun threads(q: String = ""): List<JsonObject> =
        call("/api/threads?q=" + java.net.URLEncoder.encode(q, "UTF-8")).arr("threads").map { it.jsonObject }

    suspend fun thread(id: String): JsonObject = call("/api/threads/$id")

    suspend fun rename(id: String, title: String) { call("/api/threads/$id", "PATCH", buildJsonObject { put("title", title) }) }

    suspend fun delete(id: String) { call("/api/threads/$id", "DELETE") }

    suspend fun cancel(runId: String) { call("/api/runs/$runId/cancel", "POST") }

    suspend fun approve(runId: String, requestId: String, body: JsonObject) { call("/api/runs/$runId/approvals/$requestId", "POST", body) }

    /**
     * Start a run and read its SSE stream. [onEvent] gets (eventName, data) for each frame. Returns when an ending
     * event arrives or the stream closes. A queued reply (thread already running) comes back as event "queued".
     */
    suspend fun run(threadId: String?, text: String, mode: String, onEvent: suspend (String, JsonObject) -> Unit) =
        withContext(Dispatchers.IO) {
            val body = buildJsonObject {
                put("text", text); put("mode", mode); put("web", true)
                put("attachments", JsonArray(emptyList()))
            }
            val r = Request.Builder().url(url("/api/threads/${threadId ?: "new"}/runs"))
                .header("Accept", "text/event-stream").header("X-CSRF-Token", csrf)
                .post(body.toString().toRequestBody(jsonType)).build()
            http.newCall(r).execute().use { resp ->
                if (!resp.isSuccessful) check(resp)
                val ct = resp.header("Content-Type") ?: ""
                if (!ct.startsWith("text/event-stream")) {
                    onEvent("queued", json.parseToJsonElement(resp.body!!.string()).jsonObject); return@use
                }
                readSse(resp, onEvent)
            }
        }

    /** Resume a run after a dropped connection (Last-Event-ID = last seq seen). */
    suspend fun resume(runId: String, lastSeq: Long, onEvent: suspend (String, JsonObject) -> Unit) =
        withContext(Dispatchers.IO) {
            val r = Request.Builder().url(url("/api/runs/$runId/events"))
                .header("Accept", "text/event-stream").header("Last-Event-ID", lastSeq.toString()).build()
            http.newCall(r).execute().use { resp -> if (!resp.isSuccessful) check(resp); readSse(resp, onEvent) }
        }

    private suspend fun readSse(resp: Response, onEvent: suspend (String, JsonObject) -> Unit) {
        val src = resp.body!!.source()
        var event = "message"; val data = StringBuilder()
        while (true) {
            currentCoroutineContext().ensureActive()
            val line = src.readUtf8Line() ?: break
            when {
                line.isEmpty() -> {
                    if (data.isNotEmpty()) {
                        val o = runCatching { json.parseToJsonElement(data.toString()).jsonObject }.getOrNull()
                        if (o != null) onEvent(event, o)
                        if (event in END_EVENTS) return
                    }
                    event = "message"; data.clear()
                }
                line.startsWith(":") -> Unit // keep-alive ping
                line.startsWith("event:") -> event = line.substring(6).trim()
                line.startsWith("data:") -> { if (data.isNotEmpty()) data.append('\n'); data.append(line.substring(5).removePrefix(" ")) }
            }
        }
    }

    companion object {
        val END_EVENTS = setOf("run.completed", "run.cancelled", "run.blocked", "error")
    }
}

private fun String.toHttpUrlOrNullSafe(): HttpUrl? = this.toHttpUrlOrNull()

/** The Cloud Run VM switch (android/vm-switch/main.py). Disables redirects so X-Switch-Key is never leaked (AND-02). */
class VmSwitch(private val prefs: Prefs) {
    private val http = OkHttpClient.Builder()
        .followRedirects(false)
        .followSslRedirects(false)
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(90, TimeUnit.SECONDS)
        .build()
    val configured get() = prefs.switchUrl.isNotBlank() && prefs.switchKey.isNotBlank()

    suspend fun call(action: String): JsonObject = withContext(Dispatchers.IO) {
        val target = prefs.switchUrl.toHttpUrlOrNull()
        if (target == null || !target.isHttps) {
            throw ApiError(0, "CONFIG", "VM switch URL must be a valid https:// address")
        }
        val r = Request.Builder().url(target).header("X-Switch-Key", prefs.switchKey)
            .post("""{"action":"$action"}""".toRequestBody("application/json".toMediaType())).build()
        http.newCall(r).execute().use { resp ->
            if (resp.isRedirect) throw ApiError(resp.code, "REDIRECT", "VM switch returned an unexpected redirect")
            val t = resp.body?.string() ?: ""
            val o = runCatching { Json.parseToJsonElement(t).jsonObject }.getOrNull() ?: JsonObject(emptyMap())
            if (!resp.isSuccessful) throw ApiError(resp.code, o.str("error") ?: "HTTP", o.str("detail") ?: o.str("error") ?: "HTTP ${resp.code}")
            o
        }
    }
}
