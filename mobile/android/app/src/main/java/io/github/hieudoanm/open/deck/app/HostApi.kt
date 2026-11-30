package io.github.hieudoanm.open.deck.app

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.TimeUnit

/** `GET /ports` row — listening TCP socket or bound UDP endpoint on the host. */
data class PortEntry(
    val protocol: String,
    val address: String,
    val port: Int,
    val state: String,
    val pid: Int,
    val process: String,
) {
    val endpoint: String get() = "${if (address == "*") "0.0.0.0" else address}:$port"

    fun matches(q: String): Boolean {
        val n = q.lowercase()
        return process.lowercase().contains(n) || address.lowercase().contains(n) ||
            port.toString().contains(n) || pid.toString().contains(n) ||
            protocol.lowercase().contains(n)
    }
}

/** `GET /apps` row — a running process on the host. */
data class AppEntry(
    val pid: Int,
    val name: String,
    val cpuPercent: Double,
    val memBytes: Long,
) {
    fun matches(q: String): Boolean {
        val n = q.lowercase()
        return name.lowercase().contains(n) || pid.toString().contains(n)
    }
}

/** `GET /controls` row — host hardware control (server `controls.rs`). */
data class ControlInfo(
    val id: String,
    val label: String,
    /** `toggle` | `cycle` | `level` */
    val kind: String,
    val supported: Boolean,
    val on: Boolean?,
    /** 0-100 for `level` controls. */
    val value: Int?,
    val detail: String?,
)

data class ControlsResponse(val platform: String, val controls: List<ControlInfo>)

/** Desktop clipboard entry — `GET /clipboard` row (server `clipboard.rs`). */
data class ClipboardEntry(
    val id: Long,
    val content: String,
    val isUrl: Boolean,
    val createdAt: Long,
    val copiedCount: Int,
)

// ---- Workspaces (server `workspaces.rs`) ----

data class WorkspaceWindow(
    val id: String,
    val app: String,
    val title: String?,
    val screenId: String?,
    val zoneX: Double,
    val zoneY: Double,
    val zoneW: Double,
    val zoneH: Double,
)

data class Workspace(
    val id: String,
    val name: String,
    val windows: List<WorkspaceWindow>,
    val createdAt: Long,
    val updatedAt: Long,
)

data class WorkspacesResponse(
    val supported: Boolean,
    /** `granted` | `needed` | `unsupported` */
    val permission: String,
    val workspaces: List<Workspace>,
)

data class WorkspaceRestoreResult(
    val launched: List<String>,
    val failedLaunch: List<String>,
    val placed: Int,
    val failed: Int,
)

/** Thin client for the server's host-introspection HTTP endpoints. */
class HostApi(host: String, port: String, private val token: String = "", secure: Boolean = false) {
    private val base: String
    private val client = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(5, TimeUnit.SECONDS)
        .build()

    init {
        var h = host.trim()
        // Accept bare host or pasted URL — keep only the host part.
        h = h.substringAfter("://", h).substringBefore('/').substringBefore(':')
        val p = port.trim().ifEmpty { "47821" }
        val scheme = if (secure) "https" else "http"
        base = "$scheme://$h:$p"
    }

    suspend fun ports(): List<PortEntry> = withContext(Dispatchers.IO) {
        JSONArray(get("ports").body!!.string()).objects().map { o ->
            PortEntry(
                protocol = o.optString("protocol"),
                address = o.optString("address"),
                port = o.optInt("port"),
                state = o.optString("state"),
                pid = o.optInt("pid"),
                process = o.optString("process"),
            )
        }
    }

    suspend fun apps(): List<AppEntry> = withContext(Dispatchers.IO) {
        JSONArray(get("apps").body!!.string()).objects().map { o ->
            AppEntry(
                pid = o.optInt("pid"),
                name = o.optString("name"),
                cpuPercent = o.optDouble("cpu_percent"),
                memBytes = o.optLong("mem_bytes"),
            )
        }
    }

    /** `POST /ports/kill` — SIGTERM, or SIGKILL when `force`. */
    suspend fun killPort(pid: Int, force: Boolean = false) = withContext(Dispatchers.IO) {
        val body = JSONObject().put("pid", pid).put("force", force).toString()
        post("ports/kill", body)
    }

    /** `GET /clipboard` — desktop clipboard history. */
    suspend fun clipboard(): List<ClipboardEntry> = withContext(Dispatchers.IO) {
        JSONArray(get("clipboard").body!!.string()).objects().map { o ->
            ClipboardEntry(
                id = o.optLong("id"),
                content = o.optString("content"),
                isUrl = o.optBoolean("is_url"),
                createdAt = o.optLong("created_at"),
                copiedCount = o.optInt("copied_count", 1),
            )
        }
    }

    /** `POST /clipboard` — write text to the desktop clipboard + record it. */
    suspend fun clipboardWrite(content: String) = withContext(Dispatchers.IO) {
        post("clipboard", JSONObject().put("content", content).toString())
    }

    /** `GET /controls` — host hardware controls (wifi/sound/bluetooth/keyboard/brightness). */
    suspend fun controls(): ControlsResponse = withContext(Dispatchers.IO) {
        val o = JSONObject(get("controls").body!!.string())
        val rows = o.optJSONArray("controls") ?: JSONArray()
        ControlsResponse(
            platform = o.optString("platform"),
            controls = rows.objects().map { c ->
                ControlInfo(
                    id = c.optString("id"),
                    label = c.optString("label"),
                    kind = c.optString("kind"),
                    supported = c.optBoolean("supported"),
                    on = if (c.isNull("on")) null else c.optBoolean("on"),
                    value = if (c.isNull("value")) null else c.optInt("value"),
                    detail = if (c.isNull("detail")) null else c.optString("detail"),
                )
            },
        )
    }

    /** `POST /controls` — `action` is `toggle`, `next` (cycle), or `set` (level + `value`). */
    suspend fun controlAct(id: String, action: String, value: Int? = null) =
        withContext(Dispatchers.IO) {
            val body = JSONObject().put("id", id).put("action", action)
            if (value != null) body.put("value", value)
            post("controls", body.toString())
        }

    /** `POST /open` — open `url` on the host desktop's default browser. */
    suspend fun openUrl(url: String) = withContext(Dispatchers.IO) {
        post("open", JSONObject().put("url", url).toString()).close()
    }

    /** `GET /workspaces` — saved layouts + platform support/permission. */
    suspend fun workspaces(): WorkspacesResponse = withContext(Dispatchers.IO) {
        val o = JSONObject(get("workspaces").body!!.string())
        val rows = o.optJSONArray("workspaces") ?: JSONArray()
        WorkspacesResponse(
            supported = o.optBoolean("supported"),
            permission = o.optString("permission"),
            workspaces = rows.objects().map { parseWorkspace(it) },
        )
    }

    /** `POST /workspaces` — capture the current window layout. */
    suspend fun captureWorkspace(name: String): Workspace = withContext(Dispatchers.IO) {
        val resp = post("workspaces", JSONObject().put("name", name).toString())
        parseWorkspace(JSONObject(resp.body!!.string()))
    }

    /** `POST /workspaces/{id}/restore` — launch missing apps, place windows. */
    suspend fun restoreWorkspace(id: String): WorkspaceRestoreResult = withContext(Dispatchers.IO) {
        val resp = post("workspaces/$id/restore", "{}")
        val o = JSONObject(resp.body!!.string())
        WorkspaceRestoreResult(
            launched = o.optJSONArray("launched")?.let { arr ->
                (0 until arr.length()).map { arr.getString(it) }
            } ?: emptyList(),
            failedLaunch = o.optJSONArray("failed_launch")?.let { arr ->
                (0 until arr.length()).map { arr.getString(it) }
            } ?: emptyList(),
            placed = o.optInt("placed"),
            failed = o.optInt("failed"),
        )
    }

    /** `DELETE /workspaces/{id}`. */
    suspend fun deleteWorkspace(id: String) = withContext(Dispatchers.IO) {
        val req = Request.Builder()
            .url(authed("workspaces/$id"))
            .delete()
            .build()
        val resp = client.newCall(req).execute()
        val ok = resp.isSuccessful
        resp.close()
        if (!ok) throw java.io.IOException("HTTP error")
    }

    /** `DELETE /clipboard` — clear desktop clipboard history. */
    suspend fun clipboardClear() = withContext(Dispatchers.IO) {
        val req = Request.Builder()
            .url("$base/clipboard?token=$token")
            .delete()
            .build()
        val resp = client.newCall(req).execute()
        val ok = resp.isSuccessful
        resp.close()
        if (!ok) throw java.io.IOException("HTTP error")
    }

    private fun authed(path: String): String = "$base/$path?token=$token"

    private fun parseWorkspace(o: JSONObject): Workspace {
        val wins = o.optJSONArray("windows") ?: JSONArray()
        return Workspace(
            id = o.optString("id"),
            name = o.optString("name"),
            windows = wins.objects().map { win ->
                val z = win.optJSONObject("zone") ?: JSONObject()
                WorkspaceWindow(
                    id = win.optString("id"),
                    app = win.optString("app"),
                    title = if (win.isNull("title")) null else win.optString("title"),
                    screenId = if (win.isNull("screen_id")) null else win.optString("screen_id"),
                    zoneX = z.optDouble("x"),
                    zoneY = z.optDouble("y"),
                    zoneW = z.optDouble("width"),
                    zoneH = z.optDouble("height"),
                )
            },
            createdAt = o.optLong("created_at"),
            updatedAt = o.optLong("updated_at"),
        )
    }

    private fun post(path: String, json: String): okhttp3.Response {
        val req = Request.Builder()
            .url(authed(path))
            .post(json.toRequestBody("application/json".toMediaType()))
            .build()
        val resp = client.newCall(req).execute()
        if (!resp.isSuccessful) throw java.io.IOException("HTTP ${resp.code}")
        return resp
    }

    private fun get(path: String): okhttp3.Response {
        val req = Request.Builder().url(authed(path)).build()
        val resp = client.newCall(req).execute()
        if (!resp.isSuccessful) throw java.io.IOException("HTTP ${resp.code}")
        return resp
    }
}

private fun JSONArray.objects(): List<JSONObject> =
    (0 until length()).map { getJSONObject(it) }
