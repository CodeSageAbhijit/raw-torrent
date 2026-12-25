package com.rawtorrent.app

import android.content.ContentValues
import android.content.Context
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream

/**
 * Sequentially exports completed downloads from our fast POSIX private directory
 * (`getExternalFilesDir("torrents")`) to public `Downloads/RawTorrent/` via MediaStore.
 *
 * This completely avoids the Android 11+ MediaProvider FUSE random-write penalty
 * during active P2P downloading while keeping finished files visible in the Files app!
 */
object MediaStoreExporter {
    fun exportToDownloads(context: Context, name: String): Result<String> {
        val activeRoot = File(context.getExternalFilesDir("torrents") ?: context.filesDir, "active")
        val target = File(activeRoot, name)
        val rootCanon = activeRoot.canonicalPath
        val targetCanon = target.canonicalPath
        if (targetCanon != rootCanon && !targetCanon.startsWith(rootCanon + File.separator)) {
            return Result.failure(SecurityException("Refused unsafe export path."))
        }
        if (!target.exists()) {
            return Result.failure(IllegalStateException("File not found: ${target.name}"))
        }

        return try {
            val exportedFiles = ArrayList<String>()
            if (target.isDirectory) {
                target.walkTopDown().filter { it.isFile }.forEach { f ->
                    val relParent = f.parentFile?.relativeTo(activeRoot)?.path ?: ""
                    exportSingleFile(context, f, "RawTorrent/${relParent}".trimEnd('/'))
                    exportedFiles.add(f.name)
                }
            } else {
                exportSingleFile(context, target, "RawTorrent")
                exportedFiles.add(target.name)
            }
            Result.success("Exported ${exportedFiles.size} file(s) to Downloads/RawTorrent/")
        } catch (e: Throwable) {
            Result.failure(e)
        }
    }

    private fun exportSingleFile(context: Context, file: File, relativeSubdir: String) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, file.name)
                put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/$relativeSubdir")
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: error("MediaStore insert failed for ${file.name}")

            try {
                resolver.openOutputStream(uri)?.use { out ->
                    FileInputStream(file).use { input ->
                        input.copyTo(out, bufferSize = 1024 * 1024) // 1 MiB sequential buffer!
                    }
                } ?: error("Could not open output stream for ${file.name}")

                values.clear()
                values.put(MediaStore.Downloads.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            } catch (t: Throwable) {
                runCatching { resolver.delete(uri, null, null) }
                throw t
            }
        } else {
            @Suppress("DEPRECATION")
            val destDir = File(
                Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                relativeSubdir,
            )
            destDir.mkdirs()
            val dest = File(destDir, file.name)
            FileInputStream(file).use { input ->
                FileOutputStream(dest).use { out ->
                    input.copyTo(out, bufferSize = 1024 * 1024)
                }
            }
        }
    }
}
