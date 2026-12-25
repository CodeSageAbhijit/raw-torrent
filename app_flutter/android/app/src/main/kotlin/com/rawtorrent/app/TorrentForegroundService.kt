package com.rawtorrent.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Keeps `rust_core` alive while screen is off with partial WakeLock + high-perf WifiLock,
 * live notification speeds, network/thermal feedback into Rust, and graceful Android 15
 * `onTimeout` handling.
 */
class TorrentForegroundService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var monitorJob: Job? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null
    private var connectivityManager: ConnectivityManager? = null
    private var thermalListener: PowerManager.OnThermalStatusChangedListener? = null
    @Volatile
    private var lastThermalLevel: Int = 0

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
            pushNetworkContext(caps)
        }
        override fun onLost(network: Network) {
            NativeEngine.nativeUpdateNetwork(kind = 3, thermal = lastThermalLevel, isForeground = false, isCharging = false, isCgnat = true)
        }
    }

    override fun onCreate() {
        super.onCreate()
        createChannel()
        NativeEngine.ensureInitialized(this, turboMode = true)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val snap = NativeEngine.snapshot()
        val active = snap.sessions.count { isActivelyDownloading(it) }
        if (active == 0) {
            // Android 8+ requires calling startForeground after startForegroundService()
            // before stopping; immediately remove the notification & stop the idle service.
            startForeground(NOTIFICATION_ID, buildNotification("RawTorrent", "Checking downloads…"))
            stopIdleService()
            return START_NOT_STICKY
        }
        startForeground(NOTIFICATION_ID, buildNotification("RawTorrent • $active active", "Starting download…"))
        acquireLocks()
        registerSystemMonitors()
        startMonitoring()
        return START_NOT_STICKY
    }

    private fun stopIdleService() {
        monitorJob?.cancel()
        monitorJob = null
        unregisterSystemMonitors()
        releaseLocks()
        runCatching {
            val nm = getSystemService(NotificationManager::class.java)
            nm.cancel(NOTIFICATION_ID)
        }
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Strict permanent close: if no active downloads remain when user closes the app,
        // stop seeding immediately, remove notification, release locks, and terminate process.
        val snap = NativeEngine.snapshot()
        val active = snap.sessions.count { isActivelyDownloading(it) }
        if (active == 0) {
            terminatePermanently()
        }
        super.onTaskRemoved(rootIntent)
    }

    private fun terminatePermanently() {
        releaseLocks()
        unregisterSystemMonitors()
        monitorJob?.cancel()
        runCatching { NativeEngine.nativeShutdown() }
        runCatching {
            val nm = getSystemService(NotificationManager::class.java)
            nm.cancel(NOTIFICATION_ID)
        }
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
        android.os.Process.killProcess(android.os.Process.myPid())
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        // Android 15+ 6-hour cumulative cap for `dataSync`: pause cleanly instead of crashing.
        val snap = NativeEngine.snapshot()
        snap.sessions.filter { !it.finished }.forEach { NativeEngine.nativePause(it.id) }
        updateNotification("Paused by Android 6h limit", "Tap to resume downloads")
        stopSelf()
    }

    override fun onDestroy() {
        unregisterSystemMonitors()
        releaseLocks()
        monitorJob?.cancel()
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun startMonitoring() {
        if (monitorJob?.isActive == true) return
        val autoExportedIds = HashSet<Long>()
        val chimedDoneIds = HashSet<Long>()
        monitorJob = scope.launch {
            while (true) {
                val prefs = AppPrefs.load(this@TorrentForegroundService)
                val snap = NativeEngine.snapshot()
                val active = snap.sessions.count { isActivelyDownloading(it) }

                // Play completion chime even when Flutter UI is flushed (UI Off Mode)!
                snap.sessions.filter { it.finished && chimedDoneIds.add(it.id) }.forEach {
                    if (prefs.soundEffects) {
                        SoundEffects.play(this@TorrentForegroundService, "complete")
                    }
                }

                // Auto-Export completed files sequentially via MediaStore (zero FUSE slowdown!)
                if (prefs.autoExportDownloads) {
                    snap.sessions.filter { it.finished && autoExportedIds.add(it.id) }.forEach { s ->
                        MediaStoreExporter.exportToDownloads(this@TorrentForegroundService, s.name)
                    }
                }

                // No active downloads ongoing!
                if (active == 0) {
                    if (!uiAlive) {
                        delay(800) // Allow completion chime to finish playing.
                        terminatePermanently()
                    } else {
                        // Keep app UI alive, but remove notification & release locks immediately!
                        stopIdleService()
                    }
                    break
                }

                // Battery Saver auto-pause (beats µTorrent Pro for FREE!)
                if (prefs.batterySaver && active > 0) {
                    val bm = getSystemService(Context.BATTERY_SERVICE) as android.os.BatteryManager
                    val pct = bm.getIntProperty(android.os.BatteryManager.BATTERY_PROPERTY_CAPACITY)
                    if (pct in 1..prefs.batteryThresholdPct && !bm.isCharging) {
                        snap.sessions.filter { !it.finished }.forEach { NativeEngine.nativePause(it.id) }
                    }
                }

                val primary = snap.sessions.firstOrNull { isActivelyDownloading(it) }
                val title = if (primary != null) {
                    "RawTorrent • ${primary.progressPct.toInt()}% • $active active"
                } else {
                    "RawTorrent • $active active"
                }
                val timePart = if (primary != null && primary.elapsedSecs > 0) {
                    val e = fmtDuration(primary.elapsedSecs)
                    val rem = primary.etaSecs?.let { " • ${fmtDuration(it)} left" } ?: ""
                    " • $e elapsed$rem"
                } else {
                    ""
                }
                val body = when (primary?.stallStatus) {
                    "no_seeders" -> "No seeders online (${fmtDuration(primary.stallSecs)}) • Open to manage"
                    "no_peers" -> "No peers found yet (${fmtDuration(primary.stallSecs)})"
                    "stalled" -> "Stalled for ${fmtDuration(primary.stallSecs)} • Open to manage"
                    "error" -> primary.errorMessage?.takeIf { it.isNotBlank() } ?: "Error — open app"
                    else -> String.format(
                        "↓ %.1f MB/s • %d peers%s",
                        snap.totalDownloadMbps,
                        snap.sessions.sumOf { it.peers.live },
                        timePart,
                    )
                }
                updateNotification(title, body)
                delay(1500)
            }
        }
    }

    private fun fmtDuration(sec: Long): String = when {
        sec < 60 -> "${sec}s"
        sec < 3600 -> "${sec / 60}m ${sec % 60}s"
        else -> "${sec / 3600}h ${(sec % 3600) / 60}m"
    }

    private fun registerSystemMonitors() {
        if (connectivityManager != null) return
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        connectivityManager = cm
        cm.registerDefaultNetworkCallback(networkCallback)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
            val listener = PowerManager.OnThermalStatusChangedListener { status ->
                val prefs = AppPrefs.load(this)
                val thermal = if (!prefs.thermalGuard) 0 else when (status) {
                    PowerManager.THERMAL_STATUS_NONE, PowerManager.THERMAL_STATUS_LIGHT -> 0
                    PowerManager.THERMAL_STATUS_MODERATE -> 1
                    PowerManager.THERMAL_STATUS_SEVERE -> 2
                    else -> 3
                }
                lastThermalLevel = thermal
                val caps = cm.getNetworkCapabilities(cm.activeNetwork)
                val (kind, cgnat) = classifyNetwork(caps)
                NativeEngine.nativeUpdateNetwork(kind, thermal, false, false, cgnat)
            }
            pm.addThermalStatusListener(listener)
            thermalListener = listener
        }
    }

    private fun unregisterSystemMonitors() {
        connectivityManager?.let { cm ->
            try { cm.unregisterNetworkCallback(networkCallback) } catch (_: Throwable) { }
        }
        connectivityManager = null
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && thermalListener != null) {
            try {
                val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
                pm.removeThermalStatusListener(thermalListener!!)
            } catch (_: Throwable) { }
            thermalListener = null
        }
    }

    private fun pushNetworkContext(caps: NetworkCapabilities) {
        val (kind, cgnat) = classifyNetwork(caps)
        val prefs = AppPrefs.load(this)
        if (prefs.wifiOnly && kind == 2) {
            // Switched to cellular while Wi-Fi Only is enabled: pause active downloads cleanly.
            NativeEngine.snapshot().sessions.filter { !it.finished }.forEach { NativeEngine.nativePause(it.id) }
        }
        NativeEngine.nativeUpdateNetwork(kind, thermal = lastThermalLevel, isForeground = false, isCharging = false, isCgnat = cgnat)
    }

    private fun classifyNetwork(caps: NetworkCapabilities?): Pair<Int, Boolean> {
        if (caps == null) return 3 to true
        return when {
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> 1 to false
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) -> 0 to false
            caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> 2 to true
            else -> 4 to true
        }
    }

    private fun acquireLocks() {
        val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
        if (wakeLock?.isHeld != true) {
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "RawTorrent::EngineLock").apply {
                setReferenceCounted(false)
                acquire(6 * 60 * 60 * 1000L)
            }
        }

        if (wifiLock?.isHeld != true) {
            val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            wifiLock = wm.createWifiLock(mode, "RawTorrent::WifiLock").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    private fun releaseLocks() {
        try { wakeLock?.takeIf { it.isHeld }?.release() } catch (_: Throwable) { }
        wakeLock = null
        try { wifiLock?.takeIf { it.isHeld }?.release() } catch (_: Throwable) { }
        wifiLock = null
    }

    private fun createChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                CHANNEL_ID,
                "Active Downloads",
                NotificationManager.IMPORTANCE_LOW,
            )
            val nm = getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(ch)
        }
    }

    private fun buildNotification(title: String, text: String): Notification {
        val launchIntent = Intent(this, com.rawtorrent.rawtorrent_app.MainActivity::class.java)
        val pi = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(pi)
            .build()
    }

    private fun updateNotification(title: String, text: String) {
        val nm = getSystemService(NotificationManager::class.java)
        nm.notify(NOTIFICATION_ID, buildNotification(title, text))
    }

    companion object {
        const val CHANNEL_ID = "rawtorrent_downloads"
        const val NOTIFICATION_ID = 1001

        @Volatile
        var uiAlive: Boolean = true

        fun isActivelyDownloading(s: SessionSummary): Boolean =
            !s.finished && !s.stateLabel.contains("paused", ignoreCase = true)

        fun hasActiveDownloads(): Boolean =
            runCatching { NativeEngine.snapshot().sessions.any { isActivelyDownloading(it) } }.getOrDefault(false)

        /** Starts foreground service only when at least one download is active; otherwise cancels any lingering notification. */
        fun syncState(context: Context) {
            if (hasActiveDownloads()) {
                start(context)
            } else {
                stop(context)
            }
        }

        fun start(context: Context) {
            val intent = Intent(context, TorrentForegroundService::class.java)
            runCatching {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
            }
        }

        fun stop(context: Context) {
            runCatching {
                val nm = context.getSystemService(NotificationManager::class.java)
                nm.cancel(NOTIFICATION_ID)
            }
            context.stopService(Intent(context, TorrentForegroundService::class.java))
        }
    }
}
