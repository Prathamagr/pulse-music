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
        context.startService(svc);
    }
}
