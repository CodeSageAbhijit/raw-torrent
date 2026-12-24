package com.rawtorrent.rawtorrent_app

import android.Manifest
import android.app.Activity
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import com.rawtorrent.app.AppPrefs
import com.rawtorrent.app.MediaStoreExporter
import com.rawtorrent.app.NativeEngine
import com.rawtorrent.app.RawSettings
import com.rawtorrent.app.SoundEffects
import com.rawtorrent.app.TorrentForegroundService
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream

/**
 * Thin Flutter host bridging `com.rawtorrent.app/engine` to our singleton
 * `NativeEngine` (`librawtorrent_core.so`) + `TorrentForegroundService`.
 * Keeps downloads alive in background even when the Flutter UI is closed.
 */
class MainActivity : FlutterActivity() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var channel: MethodChannel? = null
    private var pendingPickerResult: MethodChannel.Result? = null
    private var pendingMagnet: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 101)
        }
        TorrentForegroundService.uiAlive = true
        TorrentForegroundService.syncState(this)
        handleIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIntent(intent)
        pendingMagnet?.let { m ->
            pendingMagnet = null
            channel?.invokeMethod("onMagnetLink", m)
        }
    }

    private fun handleIntent(intent: Intent?) {
        val data: Uri? = intent?.data
        if (data?.scheme == "magnet") {
            pendingMagnet = data.toString()
        }
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val ch = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "com.rawtorrent.app/engine")
        channel = ch
        ch.setMethodCallHandler { call, result -> handleMethodCall(call, result) }
    }

    private fun handleMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "init" -> scope.launch {
                val ok = NativeEngine.ensureInitialized(applicationContext, turboMode = AppPrefs.load(applicationContext).profile == 3)
                val info = mapOf(
                    "ok" to ok,
                    "version" to (if (ok) runCatching { NativeEngine.nativeVersion() }.getOrDefault("0.1.0") else "0.1.0"),
                    "error" to (if (ok) "" else runCatching { NativeEngine.nativeLastError() }.getOrDefault("Engine failed to start")),
                    "ramGiB" to NativeEngine.detectedRamGiB(applicationContext),
                    "downloadPath" to NativeEngine.getDownloadPath(applicationContext),
                    "initialMagnet" to (pendingMagnet ?: ""),
                )
                pendingMagnet = null
                withContext(Dispatchers.Main) { result.success(info) }
            }

            "snapshot" -> scope.launch {
                val snap = NativeEngine.snapshot()
                val sessionsJson = JSONArray()
                snap.sessions.forEach { s ->
                    sessionsJson.put(
                        JSONObject().apply {
                            put("id", s.id)
                            put("name", s.name)
                            put("infoHash", s.infoHash)
                            put("totalBytes", s.totalBytes)
                            put("downloadedBytes", s.downloadedBytes)
                            put("uploadedBytes", s.uploadedBytes)
                            put("downloadMbps", s.downloadMbps)
                            put("uploadMbps", s.uploadMbps)
                            put("progressPct", s.progressPct)
                            put("finished", s.finished)
                            put("stateLabel", s.stateLabel)
                            put("avgPieceMs", s.avgPieceMs ?: -1L)
                            put("live", s.peers.live)
                            put("liveTcp", s.peers.liveTcp)
                            put("liveUtp", s.peers.liveUtp)
                            put("liveSeeders", s.peers.liveSeeders)
                            put("connecting", s.peers.connecting)
                            put("steals", s.peers.steals)
                            put("elapsedSecs", s.elapsedSecs)
                            put("etaSecs", s.etaSecs ?: -1L)
                        },
                    )
                }
                val root = JSONObject().apply {
                    put("totalDownloadMbps", snap.totalDownloadMbps)
                    put("totalUploadMbps", snap.totalUploadMbps)
                    put("sessions", sessionsJson)
                }.toString()
                withContext(Dispatchers.Main) { result.success(root) }
            }

            "files" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                scope.launch {
                    val list = NativeEngine.filesDetail(id)
                    val arr = JSONArray()
                    list.forEach { f ->
                        arr.put(
                            JSONObject().apply {
                                put("index", f.index)
                                put("path", f.path)
                                put("length", f.length)
                                put("downloadedBytes", f.downloadedBytes)
                                put("selected", f.selected)
                            },
                        )
                    }
                    withContext(Dispatchers.Main) { result.success(arr.toString()) }
                }
            }

            "setSelectedFiles" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                val indices = (call.argument<List<Any>>("indices") ?: emptyList()).mapNotNull { (it as? Number)?.toInt() }
                scope.launch {
                    val ok = NativeEngine.setSelectedFiles(id, indices)
                    val err = if (!ok) NativeEngine.nativeLastError() else ""
                    withContext(Dispatchers.Main) { result.success(mapOf("ok" to ok, "error" to err)) }
                }
            }

            "peers" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                val includeAll = call.argument<Boolean>("includeAll") ?: true
                scope.launch {
                    val list = NativeEngine.peersDetail(id, includeAll)
                    val arr = JSONArray()
                    list.forEach { p ->
                        arr.put(
                            JSONObject().apply {
                                put("addr", p.addr)
                                put("client", p.client)
                                put("kind", p.kind)
                                put("state", p.state)
                                put("stage", p.stage)
                                put("downloadedBytes", p.downloadedBytes)
                                put("uploadedBytes", p.uploadedBytes)
                                put("verifiedPieces", p.verifiedPieces)
                                put("avgPieceMs", p.avgPieceMs)
                                put("steals", p.steals)
                                put("errors", p.errors)
                            },
                        )
                    }
                    withContext(Dispatchers.Main) { result.success(arr.toString()) }
                }
            }

            "pieceMapBytes" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                scope.launch {
                    val data = NativeEngine.pieceMap(id)
                    if (data == null) {
                        withContext(Dispatchers.Main) { result.success(null) }
                    } else {
                        val map = mapOf(
                            "totalPieces" to data.totalPieces,
                            "pieceLength" to data.pieceLength,
                            "haveBytes" to data.bytes,
                            "inflight" to data.inflight,
                        )
                        withContext(Dispatchers.Main) { result.success(map) }
                    }
                }
            }

            "events" -> {
                val sinceSeq = (call.argument<Number>("sinceSeq") ?: 0).toLong()
                scope.launch {
                    val list = NativeEngine.recentEvents(sinceSeq)
                    val arr = JSONArray()
                    list.forEach { e ->
                        arr.put(
                            JSONObject().apply {
                                put("seq", e.seq)
                                put("tsMs", e.tsMs)
                                put("level", e.level)
                                put("tag", e.tag)
                                put("message", e.message)
                            },
                        )
                    }
                    withContext(Dispatchers.Main) { result.success(arr.toString()) }
                }
            }

            "limits" -> scope.launch {
                val l = NativeEngine.effectiveLimits()
                val map = mapOf(
                    "maxPeers" to l.maxPeersPerTorrent,
                    "minPipe" to l.minPipelineBlocks,
                    "initPipe" to l.initialPipelineBlocks,
                    "maxPipe" to l.maxPipelineBlocks,
                    "hashThreads" to l.hashThreads,
                    "transport" to l.transport,
                )
                withContext(Dispatchers.Main) { result.success(map) }
            }

            "addMagnet" -> {
                val uri = call.argument<String>("uri") ?: ""
                scope.launch {
                    val id = NativeEngine.nativeAddMagnet(uri)
                    val err = if (id < 0) NativeEngine.nativeLastError() else ""
                    if (id >= 0) TorrentForegroundService.start(applicationContext)
                    SoundEffects.play(applicationContext, if (id >= 0) "add" else "error")
                    withContext(Dispatchers.Main) { result.success(mapOf("id" to id, "error" to err)) }
                }
            }

            "addTorrentBytes" -> {
                val bytes = call.argument<ByteArray>("bytes")
                if (bytes == null || bytes.isEmpty()) {
                    result.success(mapOf("id" to -1, "error" to "Downloaded .torrent file is empty."))
                    return
                }
                scope.launch {
                    val id = NativeEngine.nativeAddTorrentBytes(bytes)
                    val err = if (id < 0) NativeEngine.nativeLastError() else ""
                    if (id >= 0) TorrentForegroundService.start(applicationContext)
                    SoundEffects.play(applicationContext, if (id >= 0) "add" else "error")
                    withContext(Dispatchers.Main) { result.success(mapOf("id" to id, "error" to err)) }
                }
            }

            "pickTorrent" -> {
                if (pendingPickerResult != null) {
                    result.error("BUSY", "Picker already open", null)
                    return
                }
                pendingPickerResult = result
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                    putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("application/x-bittorrent", "application/octet-stream", "*/*"))
                }
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_PICK_TORRENT)
            }

            "pause" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                scope.launch {
                    val ok = NativeEngine.nativePause(id)
                    TorrentForegroundService.syncState(applicationContext)
                    withContext(Dispatchers.Main) { result.success(ok) }
                }
            }

            "resume" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                scope.launch {
                    val ok = NativeEngine.nativeUnpause(id)
                    if (ok) TorrentForegroundService.start(applicationContext)
                    withContext(Dispatchers.Main) { result.success(ok) }
                }
            }

            "pauseAll" -> scope.launch {
                val n = NativeEngine.nativePauseAll()
                TorrentForegroundService.syncState(applicationContext)
                withContext(Dispatchers.Main) { result.success(n) }
            }

            "resumeAll" -> scope.launch {
                val n = NativeEngine.nativeUnpauseAll()
                if (n > 0) TorrentForegroundService.start(applicationContext)
                withContext(Dispatchers.Main) { result.success(n) }
            }

            "remove" -> {
                val id = (call.argument<Number>("id") ?: 0).toLong()
                val deleteFiles = call.argument<Boolean>("deleteFiles") ?: false
                scope.launch {
                    val ok = NativeEngine.nativeRemove(id, deleteFiles)
                    TorrentForegroundService.syncState(applicationContext)
                    withContext(Dispatchers.Main) { result.success(ok) }
                }
            }

            "export" -> {
                val name = call.argument<String>("name") ?: ""
                scope.launch {
                    val res = MediaStoreExporter.exportToDownloads(applicationContext, name)
                    withContext(Dispatchers.Main) {
                        result.success(
                            mapOf(
                                "ok" to res.isSuccess,
                                "message" to (res.getOrElse { it.message ?: "Export failed" }),
                            ),
                        )
                    }
                }
            }

            "loadPrefs" -> {
                val p = AppPrefs.load(applicationContext)
                result.success(
                    mapOf(
                        "themeMode" to p.themeMode,
                        "soundEffects" to p.soundEffects,
                        "wifiOnly" to p.wifiOnly,
                        "batterySaver" to p.batterySaver,
                        "batteryThresholdPct" to p.batteryThresholdPct,
                        "thermalGuard" to p.thermalGuard,
                        "autoExportDownloads" to p.autoExportDownloads,
                    ),
                )
            }

            "savePrefs" -> {
                val next = RawSettings(
                    profile = 3,
                    themeMode = call.argument<Int>("themeMode") ?: 0,
                    soundEffects = call.argument<Boolean>("soundEffects") ?: true,
                    wifiOnly = call.argument<Boolean>("wifiOnly") ?: false,
                    batterySaver = call.argument<Boolean>("batterySaver") ?: true,
                    batteryThresholdPct = call.argument<Int>("batteryThresholdPct") ?: 15,
                    thermalGuard = call.argument<Boolean>("thermalGuard") ?: true,
                    autoExportDownloads = call.argument<Boolean>("autoExportDownloads") ?: false,
                )
                AppPrefs.save(applicationContext, next)
                scope.launch { NativeEngine.applySettingsLimits(next) }
                result.success(true)
            }

            "playSound" -> {
                val kind = call.argument<String>("kind") ?: "click"
                SoundEffects.play(applicationContext, kind)
                result.success(true)
            }

            "playNarration" -> {
                val act = (call.argument<Number>("act") ?: 0).toInt()
                val ok = SoundEffects.playNarration(applicationContext, act)
                result.success(ok)
            }

            "stopNarration" -> {
                SoundEffects.stopNarration(applicationContext)
                result.success(true)
            }

            "enterUiOffMode" -> {
                // True UI Off Mode: keep native Rust engine alive in ForegroundService only if downloads are active,
                // then destroy this FlutterActivity (flushing Dart VM, Flutter Engine & GPU surface!).
                TorrentForegroundService.syncState(applicationContext)
                result.success(true)
                runOnUiThread {
                    finishAndRemoveTask()
                }
            }

            "getClipboard" -> {
                val text = runCatching {
                    val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    cm.primaryClip?.getItemAt(0)?.text?.toString()?.trim() ?: ""
                }.getOrDefault("")
                result.success(text)
            }

            "moveToBackground" -> {
                moveTaskToBack(true)
                result.success(true)
            }

            else -> result.notImplemented()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != REQ_PICK_TORRENT) return
        val res = pendingPickerResult ?: return
        pendingPickerResult = null
        val uri = data?.data
        if (resultCode != Activity.RESULT_OK || uri == null) {
            res.success(mapOf("cancelled" to true))
            return
        }
        scope.launch {
            try {
                val maxMetaBytes = 16L * 1024L * 1024L
                val fileSize = contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } ?: -1L
                if (fileSize > maxMetaBytes) {
                    withContext(Dispatchers.Main) {
                        res.success(mapOf("id" to -1, "error" to "File is too large. Please pick a small .torrent file."))
                    }
                    return@launch
                }
                val bytes = contentResolver.openInputStream(uri)?.use { stream ->
                    val buf = ByteArrayOutputStream()
                    val chunk = ByteArray(16 * 1024)
                    var total = 0L
                    while (true) {
                        val n = stream.read(chunk)
                        if (n <= 0) break
                        total += n
                        if (total > maxMetaBytes) error("File exceeds 16 MB — pick a .torrent file.")
                        buf.write(chunk, 0, n)
                    }
                    buf.toByteArray()
                }
                if (bytes == null || bytes.isEmpty()) {
                    withContext(Dispatchers.Main) {
                        res.success(mapOf("id" to -1, "error" to "Selected file is empty."))
                    }
                    return@launch
                }
                val id = NativeEngine.nativeAddTorrentBytes(bytes)
                val err = if (id < 0) NativeEngine.nativeLastError() else ""
                if (id >= 0) TorrentForegroundService.start(applicationContext)
                SoundEffects.play(applicationContext, if (id >= 0) "add" else "error")
                withContext(Dispatchers.Main) {
                    res.success(mapOf("id" to id, "error" to err))
                }
            } catch (t: Throwable) {
                withContext(Dispatchers.Main) {
                    res.success(mapOf("id" to -1, "error" to (t.message ?: "Read error")))
                }
            }
        }
    }

    override fun onDestroy() {
        TorrentForegroundService.uiAlive = false
        scope.cancel()
        if (isFinishing) {
            val active = runCatching {
                NativeEngine.snapshot().sessions.count { !it.finished && !it.stateLabel.contains("paused", ignoreCase = true) }
            }.getOrDefault(0)
            if (active == 0) {
                TorrentForegroundService.stop(applicationContext)
                runCatching {
                    val nm = getSystemService(android.app.NotificationManager::class.java)
                    nm.cancel(TorrentForegroundService.NOTIFICATION_ID)
                }
                runCatching { NativeEngine.nativeShutdown() }
                super.onDestroy()
                android.os.Process.killProcess(android.os.Process.myPid())
                return
            }
        }
        super.onDestroy()
    }

    companion object {
        private const val REQ_PICK_TORRENT = 2001
    }
}
