package com.filezy.app

import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.provider.Settings
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import java.util.concurrent.CompletableFuture

/** Keeps the engine alive while the app is on, also when its window is closed. */
class FilezyService : Service() {
    private var multi: WifiManager.MulticastLock? = null
    private var wifi: WifiManager.WifiLock? = null
    private var awake: PowerManager.WakeLock? = null
    private val main = Handler(Looper.getMainLooper())

    override fun onBind(i: Intent?) = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        if (i?.action == "stop") { quit(); return START_NOT_STICKY }
        front()
        if (multi == null) begin()
        return START_STICKY
    }

    private fun front() {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel("run", getString(R.string.ch_run), NotificationManager.IMPORTANCE_LOW))
        nm.createNotificationChannel(NotificationChannel("ask", getString(R.string.ch_ask), NotificationManager.IMPORTANCE_HIGH))
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 0, Intent(this, FilezyService::class.java).setAction("stop"), PendingIntent.FLAG_IMMUTABLE)
        val n = NotificationCompat.Builder(this, "run").setSmallIcon(R.drawable.ic_note).setColor(0xFF0B5C4B.toInt()).setContentTitle(getString(R.string.running)).setContentText(getString(R.string.running_text)).setContentIntent(open).setOngoing(true).addAction(0, getString(R.string.stop), stop).build()
        ServiceCompat.startForeground(this, 1, n, if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE else 0)
    }

    @SuppressLint("WakelockTimeout")
    private fun begin() {
        val w = applicationContext.getSystemService(WifiManager::class.java)
        // Without this Android drops the messages by which devices find each other.
        multi = w.createMulticastLock("filezy").apply { setReferenceCounted(false); acquire() }
        @Suppress("DEPRECATION")
        wifi = w.createWifiLock(if (Build.VERSION.SDK_INT >= 29) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else WifiManager.WIFI_MODE_FULL_HIGH_PERF, "filezy").apply { setReferenceCounted(false) }
        awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "filezy:copy").apply { setReferenceCounted(false) }
        Thread {
            engine(applicationContext)
        }.start()
        main.post(object : Runnable {
            override fun run() {
                // The phone may sleep unless something is being copied.
                val b = url.isDone && Engine.busy()
                if (b) { awake?.acquire(); wifi?.acquire() } else { if (awake?.isHeld == true) awake?.release(); if (wifi?.isHeld == true) wifi?.release() }
                main.postDelayed(this, 3000)
            }
        })
    }

    private fun quit() {
        Thread {
            if (url.isDone) Engine.bye()
            main.post { ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE); stopSelf(); MainActivity.leave(); main.postDelayed({ android.os.Process.killProcess(android.os.Process.myPid()) }, 300) }
        }.start()
    }

    companion object {
        val url = CompletableFuture<String>()
        /** Starts the engine, once. Also used by the print menu while the app itself is off. */
        @Synchronized fun engine(ctx: Context): String {
            if (!url.isDone) {
                val name = Settings.Global.getString(ctx.contentResolver, "device_name") ?: Build.MODEL
                url.complete(try { Engine.start(ctx.filesDir.path, name, Bridge(ctx)) } catch (e: Throwable) { "!$e" })
            }
            return url.get()
        }
    }
}
