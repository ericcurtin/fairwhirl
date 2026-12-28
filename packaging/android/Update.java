// SPDX-License-Identifier: Apache-2.0
package io.github.ericcurtin.fairwhirl;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageInstaller.SessionInfo;
import android.content.pm.PackageInstaller.SessionParams;
import android.net.ConnectivityManager;
import android.os.Build;
import java.io.OutputStream;

/**
 * Hands a new version to the system and hears what becomes of it. All else is in update.rs.
 * Nothing here throws: what the system refuses is told as false or as a text.
 */
public final class Update extends BroadcastReceiver {
    private static PackageInstaller.Session now;
    private static OutputStream out;
    private static volatile Intent question;
    private static volatile String said = "";

    private static PackageInstaller all(Context c) {
        return c.getPackageManager().getPackageInstaller();
    }

    private static boolean no(Exception e) {
        said = e.toString();
        return false;
    }

    /** Begins with a package of this size. Its number, or -1. Older ones that were never installed go. */
    static int open(Context c, long size) {
        said = "";
        try {
            for (SessionInfo s : all(c).getMySessions()) {
                try {
                    all(c).abandonSession(s.getSessionId());
                } catch (RuntimeException e) {
                    // It is just being installed.
                }
            }
            SessionParams p = new SessionParams(SessionParams.MODE_FULL_INSTALL);
            p.setAppPackageName(c.getPackageName());
            p.setSize(size);
            if (Build.VERSION.SDK_INT >= 31) {
                p.setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED);
            }
            int id = all(c).createSession(p);
            now = all(c).openSession(id);
            out = now.openWrite("base.apk", 0, size);
            return id;
        } catch (Exception e) {
            no(e);
            return -1;
        }
    }

    static boolean write(byte[] b) {
        try {
            out.write(b);
            return true;
        } catch (Exception e) {
            return no(e);
        }
    }

    static boolean close() {
        try {
            now.fsync(out);
            out.close();
            now.close();
            return true;
        } catch (Exception e) {
            return no(e);
        }
    }

    static boolean there(Context c, int id) {
        try {
            return all(c).getSessionInfo(id) != null;
        } catch (Exception e) {
            return no(e);
        }
    }

    /** The system closes the game when it changes over. */
    static boolean install(Context c, int id) {
        said = "";
        question = null;
        int how = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
        PendingIntent p = PendingIntent.getBroadcast(c, id, new Intent(c, Update.class), how);
        try (PackageInstaller.Session s = all(c).openSession(id)) {
            s.commit(p.getIntentSender());
            return true;
        } catch (Exception e) {
            return no(e);
        }
    }

    /** Shows the question of the system, if it has one. Only works while the game is in front. */
    static boolean ask(Context c) {
        Intent q = question;
        if (q == null) {
            return false;
        }
        try {
            c.startActivity(q.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return true;
        } catch (Exception e) {
            return no(e);
        }
    }

    /** Empty while nothing is known, "ask" when the player has to agree, or why it failed. */
    static String said() {
        return said;
    }

    /** Whether the player has allowed the game to install packages. Before that the system asks. */
    static boolean allowed(Context c) {
        try {
            return Build.VERSION.SDK_INT >= 31 && c.getPackageManager().canRequestPackageInstalls();
        } catch (Exception e) {
            return no(e);
        }
    }

    static boolean metered(Context c) {
        try {
            return c.getSystemService(ConnectivityManager.class).isActiveNetworkMetered();
        } catch (Exception e) {
            return !no(e);
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onReceive(Context c, Intent i) {
        int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            question = i.getParcelableExtra(Intent.EXTRA_INTENT);
            said = "ask";
        } else if (s != PackageInstaller.STATUS_SUCCESS) {
            question = null;
            said = s + " " + i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
        }
    }
}
