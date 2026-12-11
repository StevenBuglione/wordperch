package com.wordperch.app

import android.app.Application
import kotlinx.coroutines.MainScope
import wordperch.ui.screens.AppModel

/** Holds the app model for the life of the process, so rotation or resizing keeps the screen. */
class WordPerchApplication : Application() {
    val model: AppModel by lazy { AppModel(AndroidPlatform(this), MainScope()) }
}
