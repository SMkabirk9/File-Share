package com.filezy.app

/** The Rust engine. One per process. */
object Engine {
    init { System.loadLibrary("filezy") }
    @JvmStatic external fun start(dir: String, name: String, bridge: Bridge): String
    @JvmStatic external fun busy(): Boolean
    @JvmStatic external fun bye()
    @JvmStatic external fun give(items: Array<String>, text: String)
}
