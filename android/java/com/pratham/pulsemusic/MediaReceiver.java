package com.pratham.pulsemusic;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class MediaReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null || intent.getAction() == null) return;
        Intent svc = new Intent(context, PlaybackService.class);
        svc.setAction(intent.getAction());
        try {
            context.startService(svc);
        } catch (Throwable t) {
            // Safe fallback on Android 8+ if service was stopped while paused in background
            try {
                if (android.os.Build.VERSION.SDK_INT >= 26) {
                    context.startForegroundService(svc);
                }
            } catch (Throwable ignored) {}
        }
    }
}
