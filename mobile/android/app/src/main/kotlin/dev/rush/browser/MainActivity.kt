package dev.rush.browser

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Bundle
import android.view.ViewGroup
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * Hosts the Rush UI in a WebView. The Rust engine is compiled into
 * librush_browser.so, started on the loopback interface, and serves the
 * embedded frontend from there.
 */
class MainActivity : Activity() {

    private companion object {
        const val PORT = 12000
        const val START_URL = "http://127.0.0.1:$PORT/"

        init {
            System.loadLibrary("rush_browser")
        }
    }

    private external fun rushStart(port: Int, dataDir: String): Int

    private var webView: WebView? = null

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val started = rushStart(PORT, filesDir.absolutePath)

        val web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.settings.domStorageEnabled = true
        web.settings.useWideViewPort = true
        web.settings.loadWithOverviewMode = true
        web.webChromeClient = WebChromeClient()
        web.webViewClient = WebViewClient()

        setContentView(web, ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        webView = web
        web.loadUrl(START_URL)

        if (started != 0) {
            web.loadData(
                "<h1>Rush</h1><p>Mesin Rust gagal dijalankan (kode " + started + ").</p>",
                "text/html",
                "utf-8"
            )
        }
    }

    override fun onDestroy() {
        webView?.destroy()
        webView = null
        super.onDestroy()
    }
}
