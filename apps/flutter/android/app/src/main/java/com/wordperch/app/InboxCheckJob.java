package com.wordperch.app;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.content.SharedPreferences;
import android.os.Handler;
import android.os.Looper;
import io.flutter.FlutterInjector;
import io.flutter.embedding.engine.FlutterEngine;
import io.flutter.embedding.engine.dart.DartExecutor;
import io.flutter.plugin.common.MethodChannel;
import java.util.HashMap;
import java.util.Map;

/** Run the shared Inbox check with the protected installation. No UI or
 * permission prompt. A distributor change renews the route once. */
public final class InboxCheckJob extends JobService {
    private static final int POLL = 4701, RENEW = 4702;
    private final Handler main = new Handler(Looper.getMainLooper());
    private FlutterEngine engine;
    private AlertBridge alerts;
    private JobParameters running;

    static void schedule(Context context, boolean on) {
        JobScheduler jobs = context.getSystemService(JobScheduler.class);
        if (jobs == null) return;
        if (!on || AlertBridge.isTv(context)) {
            jobs.cancel(POLL);
        } else if (jobs.getPendingJob(POLL) == null) {
            jobs.schedule(new JobInfo.Builder(POLL, new ComponentName(context, InboxCheckJob.class))
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setPeriodic(15 * 60_000L)
                    .setPersisted(true).build());
        }
    }

    static void refresh(Context context) {
        JobScheduler jobs = context.getSystemService(JobScheduler.class);
        if (jobs == null || AlertBridge.isTv(context)) return;
        jobs.schedule(new JobInfo.Builder(RENEW, new ComponentName(context, InboxCheckJob.class))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).build());
    }

    private boolean active(SharedPreferences prefs) {
        // A write by a rolled-back client needs foreground reconciliation first.
        String legacy = prefs.getString("session.cookies", null);
        return !AlertBridge.isTv(this) && "on".equals(prefs.getString("alerts.device", null))
                && ("[]".equals(legacy) || (legacy == null && !prefs.getBoolean("wordperch.transferred", false)))
                && ("background".equals(prefs.getString("push.state", null))
                    || "on".equals(prefs.getString("push.state", null)));
    }

    @Override public boolean onStartJob(JobParameters job) {
        SharedPreferences prefs = getSharedPreferences("wordperch", MODE_PRIVATE);
        if (!active(prefs) || running != null) return false;
        running = job;
        try {
            Context app = getApplicationContext();
            engine = new FlutterEngine(app);
            DartExecutor executor = engine.getDartExecutor();
            alerts = new AlertBridge(app, executor.getBinaryMessenger());
            MethodChannel inbox = new MethodChannel(executor.getBinaryMessenger(), "wordperch/inbox");
            inbox.setMethodCallHandler((call, reply) -> {
                if (running != job) { reply.success(null); return; }
                switch (call.method) {
                    case "current":
                        Map<String, String> values = new HashMap<>();
                        for (Map.Entry<String, ?> item : prefs.getAll().entrySet()) {
                            String key = item.getKey();
                            if ((key.startsWith("alerts.") || key.startsWith("push.")) &&
                                    item.getValue() instanceof String value) values.put(key, value);
                        }
                        if (job.getJobId() == RENEW) values.put("action", "renew");
                        reply.success(active(prefs) ? values : null);
                        break;
                    case "active": reply.success(active(prefs)); break;
                    case "endpoint":
                        reply.success(UnifiedPushReceiver.endpoint(getSharedPreferences("wordperch.push", MODE_PRIVATE)));
                        break;
                    case "seen":
                        long seen = ((Number) call.arguments).longValue();
                        if (active(prefs) && seen > Long.parseLong(prefs.getString("alerts.seen", "0"))) {
                            prefs.edit().putString("alerts.seen", Long.toString(seen)).apply();
                        }
                        reply.success(null);
                        break;
                    case "done":
                        reply.success(null);
                        main.post(() -> finish(job, Boolean.TRUE.equals(call.arguments)));
                        break;
                    default: reply.notImplemented();
                }
            });
            main.postDelayed(() -> finish(job, false), 25000);
            executor.executeDartEntrypoint(new DartExecutor.DartEntrypoint(
                    FlutterInjector.instance().flutterLoader().findAppBundlePath(), "checkInbox"));
            return true;
        } catch (RuntimeException failed) {
            release();
            return false;
        }
    }

    private void finish(JobParameters job, boolean ok) {
        if (running != job) return;
        release();
        jobFinished(job, !ok);
    }

    private void release() {
        running = null;
        main.removeCallbacksAndMessages(null);
        if (alerts != null) alerts.dispose();
        if (engine != null) engine.destroy();
        alerts = null;
        engine = null;
    }

    @Override public boolean onStopJob(JobParameters job) {
        if (running == job) release();
        return true;
    }
}
