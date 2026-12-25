package com.rawtorrent.app

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

data class PeerCounts(
    val live: Int = 0,
    val liveTcp: Int = 0,
    val liveUtp: Int = 0,
    val liveSeeders: Int = 0,
    val connecting: Int = 0,
    val queued: Int = 0,
    val seen: Int = 0,
    val dead: Int = 0,
    val steals: Int = 0,
)

data class SessionSummary(
    val id: Long,
    val name: String,
    val infoHash: String,
    val totalBytes: Long,
    val downloadedBytes: Long,
    val uploadedBytes: Long,
    val downloadMbps: Double,
    val uploadMbps: Double,
    val progressPct: Double,
    val finished: Boolean,
    val stateLabel: String,
    val peers: PeerCounts,
    val avgPieceMs: Long?,
    val elapsedSecs: Long = 0,
    val etaSecs: Long? = null,
    val lastProgressSecs: Long = 0,
    val stallSecs: Long = 0,
    val stallStatus: String = "starting",
    val errorMessage: String? = null,
)

data class EngineSnapshot(
    val totalDownloadMbps: Double = 0.0,
    val totalUploadMbps: Double = 0.0,
    val sessions: List<SessionSummary> = emptyList(),
)

data class TorrentFileItem(
    val index: Int,
    val path: String,
    val length: Long,
    val downloadedBytes: Long,
    val selected: Boolean,
)

data class PeerDetail(
    val addr: String,
    val client: String,
    val kind: String,
    val state: String,
    val downloadedBytes: Long,
    val uploadedBytes: Long,
    val verifiedPieces: Int,
    val avgPieceMs: Long,
    val steals: Int,
    val stolenFrom: Int,
    val errors: Int,
) {
    /** Matches legacy RawTorrent concentric stage colors: 0=Seen, 1=Connecting, 2=Connected, 3=Fetching, 4=Verified. */
    val stage: Int
        get() = when {
            verifiedPieces > 0 -> 4
            downloadedBytes > 0 -> 3
            state.contains("live", ignoreCase = true) -> 2
            state.contains("connect", ignoreCase = true) -> 1
            else -> 0
        }

    val stageLabel: String
        get() = when {
            state.contains("dead", ignoreCase = true) -> "Dead"
            stage == 4 -> "Verified"
            stage == 3 -> "Fetching"
            stage == 2 -> "Connected"
            stage == 1 -> "Handshake"
            state.contains("queued", ignoreCase = true) -> "Queued"
            else -> "Seen"
        }
}

data class BitfieldData(
    val totalPieces: Int,
    val bytes: ByteArray,
)

data class PieceMapData(
    val totalPieces: Int,
    val pieceLength: Int,
    val bytes: ByteArray,
    val inflight: IntArray,
)

data class EngineEventItem(
    val seq: Long,
    val tsMs: Long,
    val level: String,
    val tag: String,
    val message: String,
)

data class RuntimeLimitsInfo(
    val downloadLimitBps: Long = 0,
    val uploadLimitBps: Long = 0,
    val maxPeersPerTorrent: Int = 0,
    val minPipelineBlocks: Int = 0,
    val initialPipelineBlocks: Int = 0,
    val maxPipelineBlocks: Int = 0,
    val requestTimeoutMs: Long = 0,
    val transport: String = "prefer_tcp",
    val hashThreads: Int = 0,
)

/**
 * Singleton JNI gateway to `librawtorrent_core.so` (native Rust Tokio + librqbit engine).
 * Zero JS bridge / zero WebView overhead.
 */
object NativeEngine {
    init {
        System.loadLibrary("rawtorrent_core")
    }

    @Volatile
    private var initialized = false

    external fun nativeVersion(): String
    external fun nativeLastError(): String

    private external fun nativeInit(
        context: Context,
        downloadDir: String,
        dataDir: String,
        listenPort: Int,
        profile: Int,
        tier: Int,
        fossDirectPosix: Boolean,
    ): Boolean

    external fun nativeAddMagnet(magnetUri: String): Long
    external fun nativeAddTorrentBytes(bytes: ByteArray): Long
    external fun nativePause(torrentId: Long): Boolean
    external fun nativeUnpause(torrentId: Long): Boolean
    external fun nativePauseAll(): Int
    external fun nativeUnpauseAll(): Int
    external fun nativeRemove(torrentId: Long, deleteFiles: Boolean): Boolean
    external fun nativeUpdateNetwork(
        kind: Int,
        thermal: Int,
        isForeground: Boolean,
        isCharging: Boolean,
        isCgnat: Boolean,
    )
    private external fun nativeSnapshotJson(): String
    private external fun nativePeersJson(torrentId: Long): String
    private external fun nativePeersJsonAll(torrentId: Long, includeAll: Boolean): String
    private external fun nativeFilesJson(torrentId: Long): String
    private external fun nativeSetSelectedFiles(torrentId: Long, indicesJson: String): Boolean
    private external fun nativeBitfieldBytes(torrentId: Long): ByteArray
    private external fun nativePieceMapBytes(torrentId: Long): ByteArray
    private external fun nativeEventsJson(sinceSeq: Long): String
    private external fun nativeLimitsJson(): String
    external fun nativeSetCustomLimits(
        dlLimitBps: Long,
        ulLimitBps: Long,
        maxPeers: Int,
        maxPipelineBlocks: Int,
    )
    external fun nativeSetProfile(profile: Int)
    external fun nativeShutdown()

    @Synchronized
    fun ensureInitialized(context: Context, turboMode: Boolean = true): Boolean {
        if (initialized) return true
        val appCtx = context.applicationContext

        // Android POSIX-first fast path: app-specific external storage bypasses FUSE!
        val downloadDir = File(appCtx.getExternalFilesDir("torrents") ?: appCtx.filesDir, "active")
        val dataDir = File(appCtx.filesDir, "engine_data")
        downloadDir.mkdirs()
        dataDir.mkdirs()

        val prefs = AppPrefs.load(appCtx)
        val tier = detectDeviceTier(appCtx)
        val ok = try {
            nativeInit(
                context = appCtx,
                downloadDir = downloadDir.absolutePath,
                dataDir = dataDir.absolutePath,
                listenPort = 6881,
                profile = 3,
                tier = tier,
                fossDirectPosix = com.rawtorrent.rawtorrent_app.BuildConfig.FOSS_UNRESTRICTED,
            )
        } catch (t: Throwable) {
            return false
        }
        initialized = ok
        return ok
    }

    fun applySettingsLimits(prefs: RawSettings) {
        if (!initialized) return
        try {
            nativeSetProfile(3)
        } catch (_: Throwable) { }
    }

    fun getDownloadPath(context: Context): String {
        val dir = File(context.getExternalFilesDir("torrents") ?: context.filesDir, "active")
        return dir.absolutePath
    }

    fun snapshot(): EngineSnapshot {
        if (!initialized) return EngineSnapshot()
        return try {
            val root = JSONObject(nativeSnapshotJson())
            val arr = root.optJSONArray("sessions")
            val list = ArrayList<SessionSummary>()
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    val po = o.optJSONObject("peers")
                    val peers = if (po != null) {
                        PeerCounts(
                            live = po.optInt("live"),
                            liveTcp = po.optInt("live_tcp"),
                            liveUtp = po.optInt("live_utp"),
                            liveSeeders = po.optInt("live_seeders"),
                            connecting = po.optInt("connecting"),
                            queued = po.optInt("queued"),
                            seen = po.optInt("seen"),
                            dead = po.optInt("dead"),
                            steals = po.optInt("steals"),
                        )
                    } else {
                        PeerCounts()
                    }
                    list.add(
                        SessionSummary(
                            id = o.optLong("id"),
                            name = o.optString("name", "torrent"),
                            infoHash = o.optString("info_hash"),
                            totalBytes = o.optLong("total_bytes"),
                            downloadedBytes = o.optLong("downloaded_bytes"),
                            uploadedBytes = o.optLong("uploaded_bytes"),
                            downloadMbps = o.optDouble("download_mbps", 0.0),
                            uploadMbps = o.optDouble("upload_mbps", 0.0),
                            progressPct = o.optDouble("progress_pct", 0.0),
                            finished = o.optBoolean("finished", false),
                            stateLabel = o.optString("state_label", "Live"),
                            peers = peers,
                            avgPieceMs = if (o.isNull("avg_piece_ms")) null else o.optLong("avg_piece_ms"),
                            elapsedSecs = o.optLong("elapsed_secs", 0L),
                            etaSecs = if (o.isNull("eta_secs")) null else o.optLong("eta_secs"),
                            lastProgressSecs = o.optLong("last_progress_secs", 0L),
                            stallSecs = o.optLong("stall_secs", 0L),
                            stallStatus = o.optString("stall_status", "starting"),
                            errorMessage = if (o.isNull("error_message")) null else o.optString("error_message"),
                        )
                    )
                }
            }
            EngineSnapshot(
                totalDownloadMbps = root.optDouble("total_download_mbps", 0.0),
                totalUploadMbps = root.optDouble("total_upload_mbps", 0.0),
                sessions = list,
            )
        } catch (_: Throwable) {
            EngineSnapshot()
        }
    }

    fun filesDetail(torrentId: Long): List<TorrentFileItem> {
        if (!initialized) return emptyList()
        return try {
            val arr = JSONArray(nativeFilesJson(torrentId))
            val out = ArrayList<TorrentFileItem>(arr.length())
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                out.add(
                    TorrentFileItem(
                        index = o.optInt("index"),
                        path = o.optString("path"),
                        length = o.optLong("length"),
                        downloadedBytes = o.optLong("downloaded_bytes"),
                        selected = o.optBoolean("selected", true),
                    )
                )
            }
            out
        } catch (_: Throwable) {
            emptyList()
        }
    }

    fun setSelectedFiles(torrentId: Long, indices: List<Int>): Boolean {
        if (!initialized) return false
        return try {
            val arr = JSONArray()
            indices.forEach { arr.put(it) }
            nativeSetSelectedFiles(torrentId, arr.toString())
        } catch (_: Throwable) {
            false
        }
    }

    fun peersDetail(torrentId: Long, includeAll: Boolean = true): List<PeerDetail> {
        if (!initialized) return emptyList()
        return try {
            val raw = if (includeAll) nativePeersJsonAll(torrentId, true) else nativePeersJson(torrentId)
            val arr = JSONArray(raw)
            val out = ArrayList<PeerDetail>(arr.length())
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                out.add(
                    PeerDetail(
                        addr = o.optString("addr"),
                        client = o.optString("client", "BitTorrent"),
                        kind = o.optString("kind", "TCP"),
                        state = o.optString("state", "live"),
                        downloadedBytes = o.optLong("downloaded_bytes"),
                        uploadedBytes = o.optLong("uploaded_bytes"),
                        verifiedPieces = o.optInt("verified_pieces"),
                        avgPieceMs = o.optLong("avg_piece_ms"),
                        steals = o.optInt("steals"),
                        stolenFrom = o.optInt("stolen_from"),
                        errors = o.optInt("errors"),
                    )
                )
            }
            out
        } catch (_: Throwable) {
            emptyList()
        }
    }

    fun pieceMap(torrentId: Long): PieceMapData? {
        if (!initialized) return null
        return try {
            val raw = nativePieceMapBytes(torrentId)
            if (raw.size < 16) return null
            fun readU32(offset: Int): Int =
                (raw[offset].toInt() and 0xFF) or
                    ((raw[offset + 1].toInt() and 0xFF) shl 8) or
                    ((raw[offset + 2].toInt() and 0xFF) shl 16) or
                    ((raw[offset + 3].toInt() and 0xFF) shl 24)
            val totalPieces = readU32(0)
            val pieceLen = readU32(4)
            val haveLen = readU32(8).coerceAtLeast(0)
            val inflightLen = readU32(12).coerceAtLeast(0)
            if (16 + haveLen + inflightLen * 4 > raw.size) return null
            val haveBytes = raw.copyOfRange(16, 16 + haveLen)
            val inflight = IntArray(inflightLen)
            var off = 16 + haveLen
            for (i in 0 until inflightLen) {
                inflight[i] = readU32(off)
                off += 4
            }
            PieceMapData(totalPieces, pieceLen, haveBytes, inflight)
        } catch (_: Throwable) {
            null
        }
    }

    fun recentEvents(sinceSeq: Long = 0L): List<EngineEventItem> {
        if (!initialized) return emptyList()
        return try {
            val arr = JSONArray(nativeEventsJson(sinceSeq))
            val out = ArrayList<EngineEventItem>(arr.length())
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                out.add(
                    EngineEventItem(
                        seq = o.optLong("seq"),
                        tsMs = o.optLong("ts_ms"),
                        level = o.optString("level", "INFO"),
                        tag = o.optString("tag", "ENGINE"),
                        message = o.optString("message"),
                    )
                )
            }
            out
        } catch (_: Throwable) {
            emptyList()
        }
    }

    fun effectiveLimits(): RuntimeLimitsInfo {
        if (!initialized) return RuntimeLimitsInfo()
        return try {
            val o = JSONObject(nativeLimitsJson())
            RuntimeLimitsInfo(
                downloadLimitBps = o.optLong("download_limit_bps"),
                uploadLimitBps = o.optLong("upload_limit_bps"),
                maxPeersPerTorrent = o.optInt("max_peers_per_torrent"),
                minPipelineBlocks = o.optInt("min_pipeline_blocks"),
                initialPipelineBlocks = o.optInt("initial_pipeline_blocks"),
                maxPipelineBlocks = o.optInt("max_pipeline_blocks"),
                requestTimeoutMs = o.optLong("request_timeout_ms"),
                transport = o.optString("transport", "prefer_tcp"),
                hashThreads = o.optInt("hash_threads"),
            )
        } catch (_: Throwable) {
            RuntimeLimitsInfo()
        }
    }

    fun bitfield(torrentId: Long): BitfieldData? {
        if (!initialized) return null
        return try {
            val raw = nativeBitfieldBytes(torrentId)
            if (raw.size < 4) return null
            val total = (raw[0].toInt() and 0xFF) or
                ((raw[1].toInt() and 0xFF) shl 8) or
                ((raw[2].toInt() and 0xFF) shl 16) or
                ((raw[3].toInt() and 0xFF) shl 24)
            BitfieldData(totalPieces = total, bytes = raw.copyOfRange(4, raw.size))
        } catch (_: Throwable) {
            null
        }
    }

    fun detectedRamGiB(context: Context): Double {
        return try {
            val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
            val mi = ActivityManager.MemoryInfo()
            am.getMemoryInfo(mi)
            mi.totalMem / (1024.0 * 1024.0 * 1024.0)
        } catch (_: Throwable) {
            6.0
        }
    }

    fun detectDeviceTier(context: Context): Int {
        val totalGiB = detectedRamGiB(context)
        return when {
            totalGiB <= 4.5 -> 0 // LowMobile
            totalGiB <= 9.0 -> 1 // MidMobile
            else -> 2            // FlagshipMobile
        }
    }

    fun isLowEndDevice(context: Context): Boolean = detectedRamGiB(context) <= 4.5

    fun isAndroid15OrHigher(): Boolean = Build.VERSION.SDK_INT >= 35
}
