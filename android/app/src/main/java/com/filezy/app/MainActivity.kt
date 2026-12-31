package com.filezy.app

import android.Manifest
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.webkit.WebChromeClient
import android.view.View
import android.widget.FrameLayout
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.TimeUnit

class MainActivity : ComponentActivity() {
    private lateinit var web: WebView
    private var base = ""
    private var keep = false
    private var full: View? = null

    private val files = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { answer(it) }
    private val folder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { answer(listOfNotNull(it)) }
    private val ask = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { }

    private fun answer(v: List<Uri>) {
        if (keep) for (u in v) try { contentResolver.takePersistableUriPermission(u, Intent.FLAG_GRANT_READ_URI_PERMISSION) } catch (_: SecurityException) { }
        box.offer(v.map { it.toString() }, 2, TimeUnit.SECONDS)
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(b: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(b)
        now = this
        val root = FrameLayout(this)
        root.setBackgroundColor(if (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES) 0xFF17231F.toInt() else 0xFFFFFFFF.toInt())
        web = WebView(this)
        web.setBackgroundColor(0)
        root.addView(web, FrameLayout.LayoutParams(-1, -1))
        setContentView(root)
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, i ->
            val s = i.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
            if (full == null) v.setPadding(s.left, s.top, s.right, s.bottom) else v.setPadding(0, 0, 0, 0)
            WindowInsetsCompat.CONSUMED
        }
        web.settings.apply { javaScriptEnabled = true; domStorageEnabled = true; mediaPlaybackRequiresUserGesture = false; allowFileAccess = false; allowContentAccess = false; setSupportZoom(false); textZoom = 100 }
        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean {
                if (r.url.toString().startsWith(base)) return false
                if (r.url.scheme == "http" || r.url.scheme == "https") try { startActivity(Intent(Intent.ACTION_VIEW, r.url)) } catch (_: ActivityNotFoundException) { }
                return true
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            private var done: CustomViewCallback? = null
            override fun onShowCustomView(v: View, c: CustomViewCallback) { full = v; done = c; root.addView(v, FrameLayout.LayoutParams(-1, -1)); v.setBackgroundColor(0xFF000000.toInt()); ViewCompat.requestApplyInsets(root) }
            override fun onHideCustomView() { full?.let { root.removeView(it) }; full = null; done?.onCustomViewHidden(); ViewCompat.requestApplyInsets(root) }
        }
        // The page cannot draw a PDF, so another app shows it.
        web.setDownloadListener { u, _, _, _, _ -> if (u.startsWith(base)) Thread { fetch(u) }.start() }
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() { if (full != null) web.webChromeClient?.onHideCustomView() else if (web.canGoBack()) web.goBack() else moveTaskToBack(true) }
        })
        val need = if (Build.VERSION.SDK_INT >= 33) arrayOf(Manifest.permission.POST_NOTIFICATIONS) else if (Build.VERSION.SDK_INT <= 29) arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE) else arrayOf()
        if (need.isNotEmpty() && b == null) ask.launch(need)
        ContextCompat.startForegroundService(this, Intent(this, FilezyService::class.java))
        FilezyService.url.thenAccept { u -> runOnUiThread {
            if (u.startsWith("!")) { root.addView(TextView(this).apply { text = getString(R.string.failed) + "\n\n" + u.drop(1); setPadding(60, 200, 60, 60); textSize = 17f }); return@runOnUiThread }
            base = u.substringBefore("/?") + "/"
            if (b == null) take(intent)
            web.loadUrl(u)
        } }
    }

    override fun onNewIntent(i: Intent) { super.onNewIntent(i); take(i) }
    override fun onStart() { super.onStart(); front = true; now = this }
    override fun onStop() { front = false; super.onStop() }
    override fun onDestroy() { if (now === this) now = null; box.offer(emptyList()); web.destroy(); super.onDestroy() }

    /** Something came from the share menu of another app. */
    private fun take(i: Intent?) {
        if (i == null || i.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        val v = when (i.action) {
            Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(i, Intent.EXTRA_STREAM, Uri::class.java))
            Intent.ACTION_SEND_MULTIPLE -> IntentCompat.getParcelableArrayListExtra(i, Intent.EXTRA_STREAM, Uri::class.java) ?: listOf()
            else -> return
        }.filter { it.scheme == "content" }.map { it.toString() }
        val text = if (v.isEmpty()) i.getStringExtra(Intent.EXTRA_TEXT) ?: "" else ""
        if (v.isNotEmpty() || text.isNotEmpty()) Thread { FilezyService.url.get(); Engine.give(v.toTypedArray(), text) }.start()
    }

    private fun fetch(u: String) {
        try {
            val c = URL(u).openConnection() as HttpURLConnection
            c.setRequestProperty("Cookie", CookieManager.getInstance().getCookie(base))
            val name = URLDecoder.decode((c.getHeaderField("Content-Disposition") ?: "").substringAfter("''", "file"), "UTF-8").replace('/', '_')
            val dir = File(cacheDir, "view").apply { deleteRecursively(); mkdirs() }
            val f = File(dir, name)
            c.inputStream.use { a -> f.outputStream().use { a.copyTo(it, 1 shl 18) } }
            runOnUiThread { try { startActivity(Bridge.view(this, f)) } catch (_: ActivityNotFoundException) { Toast.makeText(this, R.string.noapp, Toast.LENGTH_LONG).show() } }
        } catch (_: Exception) { runOnUiThread { Toast.makeText(this, R.string.noapp, Toast.LENGTH_LONG).show() } }
    }

    companion object {
        @Volatile var front = false
        @Volatile private var now: MainActivity? = null
        private val box = SynchronousQueue<List<String>>()

        /** Called on an engine thread: opens the chooser and waits until something is chosen. */
        @Synchronized fun pick(kind: String): List<String> {
            val a = now ?: return emptyList()
            a.runOnUiThread {
                a.keep = !kind.startsWith("send")
                try { if (kind.contains("folder")) a.folder.launch(null) else a.files.launch(arrayOf("*/*")) } catch (_: ActivityNotFoundException) { Thread { box.offer(emptyList(), 2, TimeUnit.SECONDS) }.start() }
            }
            return box.poll(30, TimeUnit.MINUTES) ?: emptyList()
        }
        fun leave() { now?.finishAndRemoveTask() }
    }
}
