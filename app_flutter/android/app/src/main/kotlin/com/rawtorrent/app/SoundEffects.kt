package com.rawtorrent.app

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.SoundPool
import android.os.Build
import android.util.Log
import com.rawtorrent.rawtorrent_app.R

/**
 * Zero-bloat native Android audio:
 * - Tiny bundled warm chimes via SoundPool (<80 KB total)
 * - Neural voice narration via MediaPlayer (decoupled from click chimes toggle)
 */
object SoundEffects {
    private const val TAG = "RawTorrentAudio"
    private var pool: SoundPool? = null
    private val ids = HashMap<String, Int>()
    private var initialized = false
    private var narrPlayer: MediaPlayer? = null
    private var focusRequest: AudioFocusRequest? = null

    @Synchronized
    fun ensureLoaded(context: Context) {
        if (initialized) return
        val appCtx = context.applicationContext
        val attrs = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build()
        val sp = SoundPool.Builder()
            .setMaxStreams(3)
            .setAudioAttributes(attrs)
            .build()
        ids["nav"] = sp.load(appCtx, R.raw.sfx_nav, 1)
        ids["click"] = sp.load(appCtx, R.raw.sfx_click, 1)
        ids["toggle"] = sp.load(appCtx, R.raw.sfx_toggle, 1)
        ids["add"] = sp.load(appCtx, R.raw.sfx_add, 1)
        ids["complete"] = sp.load(appCtx, R.raw.sfx_complete, 1)
        ids["error"] = sp.load(appCtx, R.raw.sfx_error, 1)
        ids["logo"] = sp.load(appCtx, R.raw.sfx_logo, 1)
        ids["uoff"] = sp.load(appCtx, R.raw.sfx_uoff, 1)
        pool = sp
        initialized = true
    }

    private fun requestSpeechFocus(appCtx: Context, attrs: AudioAttributes) {
        try {
            val am = appCtx.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                    .setAudioAttributes(attrs)
                    .setWillPauseWhenDucked(false)
                    .build()
                focusRequest = req
                val res = am.requestAudioFocus(req)
                Log.i(TAG, "requestAudioFocus result=$res")
            } else {
                @Suppress("DEPRECATION")
                am.requestAudioFocus(null, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
            }
        } catch (t: Throwable) {
            Log.w(TAG, "Audio focus request failed: ${t.message}")
        }
    }

    private fun abandonSpeechFocus(appCtx: Context) {
        try {
            val am = appCtx.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                focusRequest?.let { am.abandonAudioFocusRequest(it) }
                focusRequest = null
            } else {
                @Suppress("DEPRECATION")
                am.abandonAudioFocus(null)
            }
        } catch (_: Throwable) { }
    }

    @Synchronized
    fun playNarration(context: Context, act: Int): Boolean {
        val appCtx = context.applicationContext
        stopNarration(appCtx)
        return try {
            val resId = when (act) {
                0 -> R.raw.narr_act1
                1 -> R.raw.narr_act2
                2 -> R.raw.narr_act3
                3 -> R.raw.narr_act4
                4 -> R.raw.narr_act5
                5 -> R.raw.narr_act6
                6 -> R.raw.narr_act7
                7 -> R.raw.narr_act8
                8 -> R.raw.narr_act9
                else -> R.raw.narr_act10
            }
            val attrs = AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build()
            requestSpeechFocus(appCtx, attrs)

            val afd = appCtx.resources.openRawResourceFd(resId)
            if (afd == null) {
                Log.e(TAG, "openRawResourceFd returned null for act=$act resId=$resId")
                return false
            }

            val mp = MediaPlayer()
            try {
                mp.setAudioAttributes(attrs)
                mp.setVolume(1.0f, 1.0f)
                afd.use { fd ->
                    mp.setDataSource(fd.fileDescriptor, fd.startOffset, fd.length)
                }
            } catch (t: Throwable) {
                try { mp.release() } catch (_: Throwable) { }
                throw t
            }
            mp.setOnPreparedListener { player ->
                try {
                    Log.i(TAG, "Starting narration act=$act duration=${player.duration}ms")
                    player.start()
                } catch (t: Throwable) {
                    Log.e(TAG, "player.start() failed for act=$act", t)
                }
            }
            mp.setOnCompletionListener { player ->
                Log.i(TAG, "Completed narration act=$act")
                try { player.release() } catch (_: Throwable) { }
                synchronized(this@SoundEffects) {
                    if (narrPlayer === player) {
                        narrPlayer = null
                        abandonSpeechFocus(appCtx)
                    }
                }
            }
            mp.setOnErrorListener { player, what, extra ->
                Log.e(TAG, "MediaPlayer error act=$act what=$what extra=$extra")
                try { player.release() } catch (_: Throwable) { }
                synchronized(this@SoundEffects) {
                    if (narrPlayer === player) {
                        narrPlayer = null
                        abandonSpeechFocus(appCtx)
                    }
                }
                true
            }
            narrPlayer = mp
            mp.prepareAsync()
            true
        } catch (t: Throwable) {
            Log.e(TAG, "playNarration failed for act=$act", t)
            false
        }
    }

    @Synchronized
    fun stopNarration(context: Context? = null) {
        val old = narrPlayer
        narrPlayer = null
        if (old != null) {
            try {
                if (old.isPlaying) old.stop()
            } catch (_: Throwable) { }
            try { old.release() } catch (_: Throwable) { }
        }
        if (context != null) {
            abandonSpeechFocus(context.applicationContext)
        }
    }

    fun play(context: Context, kind: String) {
        try {
            if (!AppPrefs.load(context).soundEffects) return
            ensureLoaded(context)
            val id = ids[kind] ?: return
            pool?.play(id, 0.55f, 0.55f, 1, 0, 1.0f)
        } catch (t: Throwable) {
            Log.w(TAG, "SoundPool play($kind) failed: ${t.message}")
        }
    }
}
