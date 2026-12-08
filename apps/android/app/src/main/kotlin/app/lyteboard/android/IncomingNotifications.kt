package app.lyteboard.android

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import app.lyteboard.core.Received
import java.util.UUID

/** No payloads or previews enter PendingIntent extras or persistent app storage. */
internal object IncomingNotifications {
    val session: String = UUID.randomUUID().toString()
    private const val CHANNEL = "incoming-clipboard"

    fun post(context: Context, item: Received, preview: String?) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Incoming clipboard", NotificationManager.IMPORTANCE_DEFAULT))
        val intent = Intent(context, MainActivity::class.java)
            .setAction("app.lyteboard.COPY_RECEIVED")
            .setData(Uri.parse("lyteboard://received/$session/${item.sequence}"))
            .putExtra("session", session)
            .putExtra("sequence", item.sequence.toString())
            .putExtra("kind", item.kind.name)
        val copy = PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_menu_set_as)
            .setContentTitle("Clipboard received")
            .setContentText(preview ?: "Content hidden for privacy. Tap Copy to open Lyteboard and copy.")
            .setVisibility(Notification.VISIBILITY_SECRET)
            .setContentIntent(copy)
            .addAction(Notification.Action.Builder(null, "Copy", copy).build())
            .setAutoCancel(true).setTimeoutAfter(60_000).build()
        try { manager.notify(item.sequence.toInt() % 16, notification) } catch (_: SecurityException) {
            // Notifications denied: receiving and explicit in-app copy remain available.
        }
    }
}
