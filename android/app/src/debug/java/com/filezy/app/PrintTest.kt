package com.filezy.app

import android.app.Activity
import android.os.*
import android.print.*
import android.print.pdf.PrintedPdfDocument
import android.graphics.Paint

/** Stands in for another app that prints. Only in the test build. */
class PrintTest : Activity() {
    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        if (b != null) return
        getSystemService(PrintManager::class.java).print("Chalan 42", object : PrintDocumentAdapter() {
            private lateinit var at: PrintAttributes
            override fun onLayout(o: PrintAttributes?, n: PrintAttributes, c: CancellationSignal?, r: LayoutResultCallback, x: Bundle?) { at = n; r.onLayoutFinished(PrintDocumentInfo.Builder("Chalan 42.pdf").setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(1).build(), true) }
            override fun onWrite(p: Array<PageRange>, f: ParcelFileDescriptor, c: CancellationSignal?, r: WriteResultCallback) {
                val d = PrintedPdfDocument(this@PrintTest, at); val g = d.startPage(0); g.canvas.drawText("From another app", 72f, 100f, Paint().apply { textSize = 30f }); d.finishPage(g)
                ParcelFileDescriptor.AutoCloseOutputStream(f).use { d.writeTo(it) }; d.close(); r.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
            }
        }, null)
    }
}
