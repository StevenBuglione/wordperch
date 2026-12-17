package com.wordperch.app;

import android.app.Service;
import android.content.Intent;
import android.os.Binder;
import android.os.IBinder;

/** A UnifiedPush distributor can bind during delivery. No commands or data. */
public final class RaiseToForegroundService extends Service {
    private final Binder binder = new Binder();
    @Override public IBinder onBind(Intent intent) { return binder; }
}
