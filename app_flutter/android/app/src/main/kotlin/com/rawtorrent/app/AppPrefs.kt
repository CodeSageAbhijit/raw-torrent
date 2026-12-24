package com.rawtorrent.app

import android.content.Context

data class RawSettings(
    val profile: Int = 3, // Always unrestricted MaxTurbo engine speed (no confusing speed modes!)
    val themeMode: Int = 0, // 0=Auto, 1=Light, 2=Dark
    val soundEffects: Boolean = true,
    val wifiOnly: Boolean = false,
    val batterySaver: Boolean = true,
    val batteryThresholdPct: Int = 15,
    val thermalGuard: Boolean = true,
    val autoExportDownloads: Boolean = false,
)

object AppPrefs {
    private const val PREF_NAME = "rawtorrent_prefs"

    fun load(context: Context): RawSettings {
        val sp = context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
        return RawSettings(
            profile = 3,
            themeMode = sp.getInt("theme_mode", 0).coerceIn(0, 2),
            soundEffects = sp.getBoolean("sound_effects", true),
            wifiOnly = sp.getBoolean("wifi_only", false),
            batterySaver = sp.getBoolean("battery_saver", true),
            batteryThresholdPct = sp.getInt("battery_threshold_pct", 15).coerceIn(5, 45),
            thermalGuard = sp.getBoolean("thermal_guard", true),
            autoExportDownloads = sp.getBoolean("auto_export_downloads", false),
        )
    }

    fun save(context: Context, settings: RawSettings) {
        context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE).edit()
            .putInt("profile", 3)
            .putInt("theme_mode", settings.themeMode)
            .putBoolean("sound_effects", settings.soundEffects)
            .putBoolean("wifi_only", settings.wifiOnly)
            .putBoolean("battery_saver", settings.batterySaver)
            .putInt("battery_threshold_pct", settings.batteryThresholdPct)
            .putBoolean("thermal_guard", settings.thermalGuard)
            .putBoolean("auto_export_downloads", settings.autoExportDownloads)
            .apply()
    }
}
