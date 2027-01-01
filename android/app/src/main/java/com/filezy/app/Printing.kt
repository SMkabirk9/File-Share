package com.filezy.app

import android.os.Handler
import android.os.Looper
import android.print.PrintAttributes
import android.print.PrintAttributes.Margins
import android.print.PrintAttributes.MediaSize
import android.print.PrintAttributes.Resolution
import android.print.PrinterCapabilitiesInfo
import android.print.PrinterId
import android.print.PrinterInfo
import android.printservice.PrintJob
import android.printservice.PrintService
import android.printservice.PrinterDiscoverySession
import org.json.JSONArray
import org.json.JSONObject
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** Puts the printers that PCs share with Filezy into the print menu of every app on the phone. */
class Printing : PrintService() {
    private val main = Handler(Looper.getMainLooper())
    private val sizes = mapOf("A4" to MediaSize.ISO_A4, "Letter" to MediaSize.NA_LETTER, "Legal" to MediaSize.NA_LEGAL, "A5" to MediaSize.ISO_A5, "A3" to MediaSize.ISO_A3)

    override fun onCreatePrinterDiscoverySession() = object : PrinterDiscoverySession() {
        @Volatile private var on = false
        override fun onStartPrinterDiscovery(first: MutableList<PrinterId>) {
            on = true
            Thread {
                // Devices that were just switched on come in while the list is open.
                while (on) { val v = try { look() } catch (e: Exception) { emptyList() }; main.post { if (on && v.isNotEmpty()) addPrinters(v.map(::info)) }; Thread.sleep(2500) }
            }.start()
        }
        override fun onStopPrinterDiscovery() { on = false }
        override fun onValidatePrinters(v: MutableList<PrinterId>) {}
        override fun onStartPrinterStateTracking(id: PrinterId) { Thread { val v = try { look().filter { it.key == id.localId } } catch (e: Exception) { emptyList() }; main.post { if (v.isNotEmpty()) addPrinters(v.map(::info)) } }.start() }
        override fun onStopPrinterStateTracking(id: PrinterId) {}
        override fun onDestroy() { on = false }
    }

    private class Found(val key: String, val name: String, val on: String, val color: Boolean, val duplex: Boolean, val offline: Boolean)

    /** Asks the PCs, so never on the main thread. */
    private fun look(): List<Found> {
        val out = ArrayList<Found>()
        val peers = JSONArray(call("GET", "/x/peers"))
        for (i in 0 until peers.length()) {
            val p = peers.getJSONObject(i)
            if (!p.optBoolean("printers") && p.optInt("printers") == 0) continue
            val l = try { JSONArray(call("GET", "/x/p/${p.getString("id")}/printers")) } catch (e: Exception) { continue }
            for (k in 0 until l.length()) { val x = l.getJSONObject(k); out.add(Found(p.getString("id") + "|" + x.getString("name"), x.getString("name"), p.getString("name"), x.optBoolean("color"), x.optBoolean("duplex"), x.optBoolean("offline"))) }
        }
        return out
    }

    /** Android hands out printer ids on the main thread only and ends the app otherwise. */
    private fun info(x: Found): PrinterInfo {
        val id = generatePrinterId(x.key)
        val c = PrinterCapabilitiesInfo.Builder(id)
        for (s in sizes.values) c.addMediaSize(s, s == MediaSize.ISO_A4)
        c.addResolution(Resolution("r", "300 dpi", 300, 300), true).setMinMargins(Margins.NO_MARGINS)
        if (x.color) c.setColorModes(PrintAttributes.COLOR_MODE_COLOR or PrintAttributes.COLOR_MODE_MONOCHROME, PrintAttributes.COLOR_MODE_COLOR) else c.setColorModes(PrintAttributes.COLOR_MODE_MONOCHROME, PrintAttributes.COLOR_MODE_MONOCHROME)
        if (x.duplex) c.setDuplexModes(PrintAttributes.DUPLEX_MODE_NONE or PrintAttributes.DUPLEX_MODE_LONG_EDGE or PrintAttributes.DUPLEX_MODE_SHORT_EDGE, PrintAttributes.DUPLEX_MODE_NONE)
        return PrinterInfo.Builder(id, x.name, if (x.offline) PrinterInfo.STATUS_UNAVAILABLE else PrinterInfo.STATUS_IDLE).setDescription(x.on).setCapabilities(c.build()).build()
    }

    override fun onPrintJobQueued(j: PrintJob) {
        // All of this may only be asked on the main thread.
        val i = j.info
        val to = i.printerId?.localId ?: return
        val f = j.document.data ?: return
        val a = i.attributes
        val q = mapOf("name" to i.label.removeSuffix(".pdf") + ".pdf", "printer" to to.substringAfter('|'), "copies" to i.copies.toString(),
            "color" to if (a.colorMode == PrintAttributes.COLOR_MODE_MONOCHROME) "gray" else "color",
            "duplex" to when (a.duplexMode) { PrintAttributes.DUPLEX_MODE_LONG_EDGE -> "long"; PrintAttributes.DUPLEX_MODE_SHORT_EDGE -> "short"; else -> "none" },
            "paper" to (sizes.entries.firstOrNull { it.value.id == a.mediaSize?.id }?.key ?: "A4"), "orient" to "auto", "pages" to "", "scale" to "fit")
        j.start()
        Thread {
            val peer = to.substringBefore('|')
            val err = try {
                val id = JSONObject(android.os.ParcelFileDescriptor.AutoCloseInputStream(f).use { call("POST", "/x/p/$peer/print?" + q.entries.joinToString("&") { it.key + "=" + URLEncoder.encode(it.value, "UTF-8") }, it) }).getString("id")
                var s: JSONObject
                while (true) { s = JSONObject(call("GET", "/x/p/$peer/print/$id")); if (s.getString("state") in listOf("done", "error", "cancelled")) break; Thread.sleep(700) }
                if (s.getString("state") == "done") null else getString(R.string.noprint)
            } catch (e: Exception) { getString(R.string.noprint) }
            main.post { if (err == null) j.complete() else j.fail(err) }
        }.start()
    }
    override fun onRequestCancelPrintJob(j: PrintJob) { j.cancel() }

    private var cookie = ""
    /** Talks to the engine in this same app, as its own window does. */
    private fun call(how: String, path: String, body: InputStream? = null): String {
        val u = FilezyService.engine(applicationContext)
        if (u.startsWith("!")) throw IllegalStateException(u)
        if (cookie.isEmpty()) { val c = URL(u).openConnection() as HttpURLConnection; c.instanceFollowRedirects = false; cookie = (c.getHeaderField("Set-Cookie") ?: "").substringBefore(';'); c.disconnect() }
        val c = URL(u.substringBefore("/?") + path).openConnection() as HttpURLConnection
        c.requestMethod = how; c.setRequestProperty("Cookie", cookie); c.setRequestProperty("x-fz", "1"); c.connectTimeout = 5000
        if (body != null) { c.doOutput = true; c.setChunkedStreamingMode(1 shl 16); c.outputStream.use { body.copyTo(it, 1 shl 16) } }
        if (c.responseCode >= 300) throw IllegalStateException("${c.responseCode}")
        return c.inputStream.use { it.readBytes().toString(Charsets.UTF_8) }
    }
}
