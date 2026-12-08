package app.lyteboard.android

import android.app.Application
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.lyteboard.core.Connection
import app.lyteboard.core.saveSupport
import app.lyteboard.core.clearDiagnostics
import app.lyteboard.core.diagnosticEvent
import app.lyteboard.core.claimUpdate
import app.lyteboard.core.releaseUpdate
import app.lyteboard.core.supportSettings
import app.lyteboard.core.diagnosticLogs as loadDiagnosticLogs
import app.lyteboard.core.Kind
import app.lyteboard.core.Mobile
import app.lyteboard.core.Snapshot
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

class MainActivity : ComponentActivity() {
    private val model by viewModels<PeerModel>()

    private val notificationPermission = registerForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.RequestPermission(),
    ) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { CompanionScreen(model) }
        receiveShare(intent)
        if (savedInstanceState == null && android.os.Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            notificationPermission.launch(android.Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        receiveShare(intent)
    }

    private fun receiveShare(incoming: Intent) {
        if (incoming.action == "app.lyteboard.COPY_RECEIVED") {
            model.copyNotification(incoming)
            setIntent(Intent(this, MainActivity::class.java).setAction(Intent.ACTION_MAIN))
        }
        if (incoming.action == Intent.ACTION_SEND) {
            model.prepare { readShared(applicationContext, incoming) }
            setIntent(Intent(this, MainActivity::class.java).setAction(Intent.ACTION_MAIN))
        }
    }

    override fun onStart() {
        super.onStart()
        model.foregroundChanged(true)
    }

    override fun onStop() {
        model.foregroundChanged(false)
        super.onStop()
    }
}

internal enum class Appearance(val label: String) { SYSTEM("System"), LIGHT("Light"), DARK("Dark") }

internal class PeerModel(application: Application) : AndroidViewModel(application) {
    private val app = application
    private val settings = app.getSharedPreferences("companion", 0)
    private val history = LocalHistory(app)
    private var watcher: LanChanges? = null
    private var discovery: Discovery? = null
    private var refresh: Job? = null
    private var sending: Job? = null
    private var opening = false
    private var visible = false

    var mobile by mutableStateOf<Mobile?>(null)
        private set
    var snapshot by mutableStateOf<Snapshot?>(null)
        private set
    var openingError by mutableStateOf<String?>(null)
        private set
    var feedback by mutableStateOf<String?>(null)
        private set
    var draft by mutableStateOf<Content?>(null)
        private set
    var busy by mutableStateOf(false)
        private set
    var historyRows by mutableStateOf(emptyList<HistoryRow>())
        private set
    var historyError by mutableStateOf<String?>(null)
        private set
    var historyEnabled by mutableStateOf(settings.getBoolean("history", false))
        private set
    var notificationPreviews by mutableStateOf(settings.getBoolean("notificationPreviews", false))
        private set

    fun updateNotificationPreviews(enabled: Boolean) {
        settings.edit().putBoolean("notificationPreviews", enabled).apply()
        notificationPreviews = enabled
    }

    var discover by mutableStateOf(settings.getBoolean("discovery", true))
        private set
    var appearance by mutableStateOf(
        Appearance.entries.firstOrNull { it.name == settings.getString("theme", null) } ?: Appearance.SYSTEM,
    )
        private set
    var retention by mutableStateOf(Retention(
        settings.getInt("count", 100).coerceIn(1, 500),
        settings.getInt("mib", 100).coerceIn(1, 256),
        settings.getInt("days", 7).coerceIn(1, 365),
    ))
        private set

    private val supportPath get() = app.noBackupFilesDir.resolve("support").absolutePath
    var updateChecks by mutableStateOf(false); private set
    var diagnosticLogs by mutableStateOf(false); private set
    var supportStatus by mutableStateOf(""); private set
    private var checkingUpdates = false

    fun setSupport(updates: Boolean, diagnostics: Boolean) {
        viewModelScope.launch { safely {
            withContext(Dispatchers.IO) { saveSupport(supportPath, updates, diagnostics) }
            updateChecks = updates; diagnosticLogs = diagnostics
        } }
    }
    var diagnosticText by mutableStateOf(""); private set
    fun viewLogs() { viewModelScope.launch { safely { diagnosticText = withContext(Dispatchers.IO) { loadDiagnosticLogs(supportPath) } } } }
    fun clearLogs() { viewModelScope.launch { safely { withContext(Dispatchers.IO) { clearDiagnostics(supportPath) }; supportStatus = "Logs cleared."; diagnosticText = "" } } }
    fun logSupport(kind: UByte) { viewModelScope.launch(Dispatchers.IO) {
        runCatching { diagnosticEvent(supportPath, (System.currentTimeMillis()/1000).toULong(), kind) }
    } }
    fun checkUpdates(manual: Boolean = true) {
        if (checkingUpdates) return
        checkingUpdates = true
        viewModelScope.launch {
            try {
                val result = withContext(Dispatchers.IO) {
                    if (!claimUpdate(supportPath, manual, (System.currentTimeMillis()/1000).toULong())) return@withContext null
                    runCatching { diagnosticEvent(supportPath, (System.currentTimeMillis()/1000).toULong(), 1u) }
                    val connection = java.net.URL("https://api.github.com/repos/arielyte/lyteboard/releases/latest").openConnection() as javax.net.ssl.HttpsURLConnection
                    try {
                        connection.connectTimeout = 5000; connection.readTimeout = 5000
                        connection.instanceFollowRedirects = false
                        connection.setRequestProperty("User-Agent", "Lyteboard-update-check")
                        connection.setRequestProperty("Accept", "application/vnd.github+json")
                        val deadline = System.nanoTime() + 10_000_000_000L
                        check(connection.responseCode == 200) { when(connection.responseCode) { 404 -> "No stable release is available yet."; 403, 429 -> "GitHub rate limit reached. Try later."; else -> "GitHub unavailable. Try later." } }
                        val bytes = connection.inputStream.use { input ->
                            val output = java.io.ByteArrayOutputStream()
                            val buffer = ByteArray(4096)
                            while (true) {
                                check(System.nanoTime() < deadline) { "Update check timed out." }
                                connection.readTimeout = ((deadline - System.nanoTime()) / 1_000_000L).coerceIn(1, 5000).toInt()
                                val count = input.read(buffer, 0, minOf(buffer.size, 65537 - output.size()))
                                if (count < 0) break
                                output.write(buffer, 0, count)
                                check(output.size() <= 65536) { "Release response too large." }
                            }
                            output.toByteArray()
                        }
                        check(bytes.size <= 65536) { "Release response too large." }
                        releaseUpdate(bytes) ?: "current"
                    } finally { connection.disconnect() }
                }
                if (result != null) {
                    supportStatus = if (result == "current") "No newer stable release found." else "A newer stable release is available on GitHub."
                    logSupport(if(result == "current") 3u else 2u)
                    if (result != "current") report(supportStatus)
                }
            } catch (failure: Exception) {
                supportStatus = when(failure) {
                    is java.net.SocketTimeoutException -> "Update check timed out. Try later."
                    is IllegalStateException -> failure.message ?: "Update check unavailable."
                    else -> "Could not check updates. Check internet access or try later."
                }
                logSupport(4u)
            }
            finally { checkingUpdates = false }
        }
    }

    init {
        open()
        viewModelScope.launch {
            safely { val c = withContext(Dispatchers.IO) { supportSettings(supportPath) }; updateChecks=c.updates; diagnosticLogs=c.diagnostics }
            logSupport(0u)
            while (true) { if (visible) { checkUpdates(false); logSupport(8u) }; delay(3600000) }
        }
    }

    fun open() {
        if (opening || mobile != null) return
        opening = true
        openingError = null
        viewModelScope.launch {
            try {
                val endpoint = withContext(Dispatchers.IO) {
                    CredentialProtection(app.noBackupFilesDir).open("Lyteboard Android")
                }
                mobile = endpoint
                endpoint.setHistoryEnabled(historyEnabled)
                if (visible) start(endpoint)
            } catch (error: CancellationException) {
                throw error
            } catch (failure: Exception) {
                openingError = failure.message ?: "Could not open your protected device profile."
            } catch (_: LinkageError) {
                openingError = "Could not load the Lyteboard library."
            } finally {
                opening = false
            }
        }
    }

    fun foregroundChanged(value: Boolean) {
        visible = value
        if (value) {
            mobile?.let(::start)
            checkUpdates(false)
        } else {
            discovery?.close()
            discovery = null
            watcher?.close()
            watcher = null
            refresh?.cancel()
            refresh = null
            mobile?.setActive(false)
            if (busy) {
                sending?.cancel()
                report("Sending stopped when Lyteboard left the foreground.")
            }
        }
    }

    private fun start(endpoint: Mobile) {
        endpoint.setActive(true)
        if (watcher == null) watcher = LanChanges(app) {
            endpoint.networkChanged()
            updateDiscovery(endpoint)
        }
        updateDiscovery(endpoint)
        refreshHistory()
        if (refresh == null) refresh = viewModelScope.launch {
            var ticks = 0
            while (true) {
                safely {
                    snapshot = withContext(Dispatchers.IO) { endpoint.snapshot() }
                    repeat(16) {
                        val received = endpoint.nextReceivedNotification() ?: return@repeat
                        IncomingNotifications.post(app, received, endpoint.notificationPreview(received.sequence, notificationPreviews))
                        logSupport(5u)
                    }
                    if (historyEnabled) {
                        val limits = retention
                        historySafely {
                            val rows = withContext(Dispatchers.IO) {
                                var changed = false
                                repeat(4) {
                                    val item = endpoint.nextHistoryItem() ?: return@repeat
                                    try {
                                        history.add(item, limits)
                                    } finally {
                                        item.bytes.fill(0)
                                    }
                                    changed = true
                                }
                                // Enforce age retention even on idle foreground sessions.
                                if (++ticks >= 120) {
                                    history.cleanup(limits)
                                    ticks = 0
                                    changed = true
                                }
                                if (changed) history.list() else null
                            }
                            rows?.let { historyRows = it }
                        }
                    }
                }
                delay(500)
            }
        }
    }

    private fun updateDiscovery(endpoint: Mobile) {
        discovery?.close()
        discovery = if (visible && discover) Discovery(app, endpoint::discoveryHint).also { it.start() } else null
    }

    fun setDiscovery(enabled: Boolean) {
        discover = enabled
        settings.edit().putBoolean("discovery", enabled).apply()
        mobile?.let(::updateDiscovery)
    }

    fun changeAppearance(value: Appearance) {
        appearance = value
        settings.edit().putString("theme", value.name).apply()
    }

    fun setHistory(enabled: Boolean) {
        historyEnabled = enabled
        mobile?.setHistoryEnabled(enabled)
        settings.edit().putBoolean("history", enabled).apply()
        refreshHistory()
    }

    fun saveRetention(value: Retention) {
        retention = value
        settings.edit().putInt("count", value.entries).putInt("mib", value.mib).putInt("days", value.days).apply()
        refreshHistory()
    }

    private fun refreshHistory() {
        if (!historyEnabled) {
            historyRows = emptyList()
            historyError = null
            return
        }
        val limits = retention
        viewModelScope.launch {
            historySafely {
                val rows = withContext(Dispatchers.IO) { history.cleanup(limits); history.list() }
                if (historyEnabled) historyRows = rows
            }
        }
    }

    fun delete(row: HistoryRow) = changeHistory { history.delete(row.id) }
    fun clearHistory() = changeHistory { history.clear() }

    private fun changeHistory(operation: () -> Unit) {
        viewModelScope.launch {
            historySafely {
                withContext(Dispatchers.IO) { operation() }
                refreshHistory()
            }
        }
    }

    private suspend fun historySafely(action: suspend () -> Unit) {
        try {
            action()
            historyError = null
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            historyError = "Could not access local history."
        }
    }

    fun operation(action: (Mobile) -> Unit) {
        val endpoint = mobile ?: return report("Wait for the device profile to open.")
        viewModelScope.launch {
            safely { withContext(Dispatchers.IO) { action(endpoint) } }
        }
    }

    fun connectDevice(id: String, address: String) {
        val endpoint = mobile ?: return
        viewModelScope.launch {
            safely {
                val connected = withContext(Dispatchers.IO) {
                    val canonical = endpoint.connect(id, address)
                    withTimeoutOrNull(12_000) {
                        while (endpoint.snapshot().devices.none {
                            it.id == id && it.connection == Connection.CONNECTED && it.address == canonical
                        }) delay(200)
                        true
                    }
                }
                if (visible) report(if (connected == true) "Device connected." else
                    "Could not connect. Check the Linux listener IP and port, the TCP firewall rule, and Wi-Fi client isolation.")
            }
        }
    }

    fun prepare(loader: () -> Content) {
        viewModelScope.launch {
            safely {
                draft = withContext(Dispatchers.IO) { loader() }
            }
        }
    }

    fun clearDraft() { draft = null }

    fun openContent(sequence: ULong, kind: app.lyteboard.core.Kind, done: (Content) -> Unit) {
        val endpoint = mobile ?: return
        viewModelScope.launch {
            safely { done(withContext(Dispatchers.IO) { Content(kind, endpoint.receivedBytes(sequence)) }) }
        }
    }

    fun copyNotification(intent: Intent) {
        viewModelScope.launch {
            safely {
                check(intent.getStringExtra("session") == IncomingNotifications.session) { "That received item is no longer available." }
                val sequence = intent.getStringExtra("sequence")?.toULongOrNull() ?: error("That received item is unavailable.")
                val kind = Kind.valueOf(intent.getStringExtra("kind") ?: "")
                val endpoint = mobile ?: error("That received item is no longer available.")
                val bytes = withContext(Dispatchers.IO) { endpoint.receivedBytes(sequence) }
                try { copyContent(app, Content(kind, bytes)); report("Copied.") }
                finally { bytes.fill(0) }
            }
        }
    }

    fun openHistory(row: HistoryRow, done: (Content) -> Unit) {
        viewModelScope.launch {
            safely { done(withContext(Dispatchers.IO) { history.load(row).copy(allowOffline = false) }) }
        }
    }

    fun share(content: Content) { draft = content }

    fun send(content: Content, recipients: Set<String>) {
        val endpoint = mobile ?: return
        if (sending?.isActive == true || recipients.isEmpty()) return
        busy = true
        draft = null
        sending = viewModelScope.launch {
            var delivered = 0
            var queued = 0
            var lastFailure: String? = null
            try {
                for ((index, id) in recipients.withIndex()) {
                    if (!visible) break
                    val status = withContext(Dispatchers.IO) {
                        try {
                            val queuedId = endpoint.sendManual(id, content.kind, content.bytes, content.onlineOnly)
                            if (queuedId != null) return@withContext "Queued"
                            withTimeoutOrNull(75_000) {
                                var value = endpoint.snapshot().sendStatus
                                while (value == "Sending…") {
                                    delay(150)
                                    value = endpoint.snapshot().sendStatus
                                }
                                value
                            } ?: "Delivery timed out."
                        } catch (error: CancellationException) {
                            throw error
                        } catch (failure: Exception) {
                            failure.message ?: "Transfer failed."
                        }
                    }
                    if (status == "Delivered.") delivered++ else if (status == "Queued") queued++ else lastFailure = status.ifBlank { "Connection closed." }
                    if (index + 1 < recipients.size) report("Sending to ${index + 2} of ${recipients.size}…")
                }
                val missing = recipients.size - delivered - queued
                report(when {
                    queued > 0 -> "Delivered to $delivered, queued for $queued. ${lastFailure.orEmpty()}".trim()
                    missing == 0 -> "Delivered to $delivered ${if (delivered == 1) "device" else "devices"}."
                    delivered == 0 -> lastFailure ?: "Delivery stopped when Lyteboard left the foreground."
                    else -> "Delivered to $delivered of ${recipients.size} devices. ${lastFailure.orEmpty()}".trim()
                })
            } finally {
                busy = false
            }
        }
    }

    fun report(value: String?) { feedback = value }

    private suspend fun safely(action: suspend () -> Unit) {
        try {
            action()
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            report(error.message ?: "Could not complete the operation.")
        }
    }

    override fun onCleared() {
        foregroundChanged(false)
        mobile?.close()
        history.close()
    }
}
