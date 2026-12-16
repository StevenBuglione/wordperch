package com.wordperch.app;

import android.content.Context;
import io.flutter.plugin.common.BinaryMessenger;

/** Release and profile builds have no local account channel or OAuth runtime. */
final class AccountPreview {
    static Runnable attach(Context context, BinaryMessenger messenger) { return null; }
}
