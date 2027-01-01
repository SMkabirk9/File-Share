package com.filezy.app

import android.app.DownloadManager
import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Point
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.OpenableColumns
import android.util.Base64
import android.util.Size
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.concurrent.ConcurrentHashMap

/** Called from the engine's own threads. Null means "not there" or "not allowed". */
class Bridge(private val ctx: Context) {
    private class Doc(val id: String, val dir: Boolean)
    private val seen = ConcurrentHashMap<String, Doc>()
    private val cols = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED)

    private fun entry(name: String, dir: Boolean, size: Long, at: Long) = JSONObject().put("n", name).put("d", dir).put("s", if (dir) 0 else maxOf(size, 0)).put("m", at / 1000)
    private fun tree(u: Uri) = DocumentsContract.isTreeUri(u)

    /** Finds the document behind a path such as "Holiday/1.jpg" inside a shared folder. */
    private fun find(uri: Uri, rel: String): Doc? {
        if (rel.isEmpty()) return Doc(DocumentsContract.getTreeDocumentId(uri), true)
        seen["$uri\n$rel"]?.let { return it }
        val up = rel.substringBeforeLast('/', "")
        children(uri, up)
        return seen["$uri\n$rel"]
    }

    private fun children(uri: Uri, rel: String): List<JSONObject>? {
        val doc = find(uri, rel) ?: return null
        if (!doc.dir) return null
        val out = ArrayList<JSONObject>()
        ctx.contentResolver.query(DocumentsContract.buildChildDocumentsUriUsingTree(uri, doc.id), cols, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val name = c.getString(1) ?: continue
                if (name.contains('/')) continue
                val dir = c.getString(2) == Document.MIME_TYPE_DIR
                if (seen.size > 200_000) seen.clear()
                seen["$uri\n" + if (rel.isEmpty()) name else "$rel/$name"] = Doc(c.getString(0), dir)
                out.add(entry(name, dir, if (c.isNull(3)) 0 else c.getLong(3), if (c.isNull(4)) 0 else c.getLong(4)))
            }
        } ?: return null
        return out
    }

    fun list(uri: String, rel: String): String? = quiet { children(Uri.parse(uri), rel)?.let { JSONArray(it).toString() } }

    fun stat(uri: String, rel: String): String? = quiet {
        val u = Uri.parse(uri)
        if (tree(u)) {
            val doc = find(u, rel) ?: return@quiet null
            ctx.contentResolver.query(DocumentsContract.buildDocumentUriUsingTree(u, doc.id), cols, null, null, null)?.use { c ->
                if (!c.moveToFirst()) null else entry(c.getString(1) ?: "?", c.getString(2) == Document.MIME_TYPE_DIR, if (c.isNull(3)) 0 else c.getLong(3), if (c.isNull(4)) 0 else c.getLong(4)).toString()
            }
        } else ctx.contentResolver.query(u, null, null, null, null)?.use { c ->
            if (!c.moveToFirst()) return@use null
            fun col(n: String) = c.getColumnIndex(n).takeIf { it >= 0 && !c.isNull(it) }
            val name = col(OpenableColumns.DISPLAY_NAME)?.let { c.getString(it) } ?: u.lastPathSegment ?: "file"
            val at = col(Document.COLUMN_LAST_MODIFIED)?.let { c.getLong(it) } ?: 0
            // Some apps do not tell the size; the opened file does.
            val size = col(OpenableColumns.SIZE)?.let { c.getLong(it) } ?: ctx.contentResolver.openFileDescriptor(u, "r")?.use { it.statSize } ?: 0
            entry(name.replace('/', '_'), false, size, at).toString()
        }
    }

    fun open(uri: String, rel: String): String? = quiet {
        val u = Uri.parse(uri)
        val d = if (tree(u)) DocumentsContract.buildDocumentUriUsingTree(u, (find(u, rel) ?: return@quiet null).id) else u
        ctx.contentResolver.openFileDescriptor(d, "r")?.detachFd()?.toString()
    }

    /** A small JPEG of a photo or video, in letters. */
    fun thumb(uri: String, rel: String): String? = quiet {
        val u = Uri.parse(uri)
        val d = if (tree(u)) DocumentsContract.buildDocumentUriUsingTree(u, (find(u, rel) ?: return@quiet null).id) else u
        val b = if (Build.VERSION.SDK_INT >= 29) ctx.contentResolver.loadThumbnail(d, Size(320, 320), null) else DocumentsContract.getDocumentThumbnail(ctx.contentResolver, d, Point(320, 320), null) ?: return@quiet null
        val o = ByteArrayOutputStream()
        b.compress(Bitmap.CompressFormat.JPEG, 78, o)
        Base64.encodeToString(o.toByteArray(), Base64.NO_WRAP)
    }

    /** Shows the system's file chooser and waits for the answer. */
    fun pick(kind: String, @Suppress("UNUSED_PARAMETER") x: String): String = JSONArray(MainActivity.pick(kind)).toString()

    fun show(path: String, @Suppress("UNUSED_PARAMETER") x: String): String? = quiet {
        val f = File(path)
        val i = if (f.isFile) view(ctx, f) else Intent(DownloadManager.ACTION_VIEW_DOWNLOADS)
        Handler(Looper.getMainLooper()).post {
            try { ctx.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: ActivityNotFoundException) { Toast.makeText(ctx, R.string.noapp, Toast.LENGTH_LONG).show() }
        }
        "ok"
    }

    fun event(json: String, @Suppress("UNUSED_PARAMETER") x: String): String? = quiet {
        val e = JSONObject(json)
        val t = e.getString("t")
        // The gallery learns about new photos only when told.
        if (t == "received" || t == "finished") (if (t == "received") e.optString("path") else e.optJSONObject("job")?.takeIf { it.optBoolean("get") }?.optString("dest"))?.let { scan(File(it)) }
        if (MainActivity.front) return@quiet null
        val who = e.optJSONObject("offer")?.optString("name") ?: ""
        val say = when (t) {
            "offer" -> ctx.getString(R.string.wants, who)
            "text" -> ctx.getString(R.string.wrote, who)
            "received" -> ctx.getString(R.string.came, who)
            else -> e.getJSONObject("job").takeIf { it.optBoolean("get") }?.let { ctx.getString(R.string.copied, it.optString("title")) } ?: return@quiet null
        }
        val go = PendingIntent.getActivity(ctx, 1, Intent(ctx, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(ctx, "ask").setSmallIcon(R.drawable.ic_note).setColor(0xFF0B5C4B.toInt()).setContentTitle("Filezy").setContentText(say).setContentIntent(go).setAutoCancel(true).setPriority(NotificationCompat.PRIORITY_HIGH).build()
        if (NotificationManagerCompat.from(ctx).areNotificationsEnabled()) NotificationManagerCompat.from(ctx).notify((System.nanoTime() / 1_000_000 % 100_000).toInt() + 10, n)
        null
    }

    private fun scan(f: File) {
        val v = if (f.isDirectory) f.walkTopDown().maxDepth(6).filter { it.isFile && !it.name.endsWith(".filezy-part") }.sortedByDescending { it.lastModified() }.take(2000).toList() else listOf(f)
        if (v.isNotEmpty()) MediaScannerConnection.scanFile(ctx, v.map { it.path }.toTypedArray(), null, null)
    }

    private inline fun <T> quiet(f: () -> T?): T? = try { f() } catch (e: Exception) { null }

    companion object {
        fun view(ctx: Context, f: File): Intent {
            val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(f.extension.lowercase()) ?: "application/octet-stream"
            return Intent(Intent.ACTION_VIEW).setDataAndType(FileProvider.getUriForFile(ctx, "com.filezy.app.files", f), mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
    }
}
