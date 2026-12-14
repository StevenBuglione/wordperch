package wordperch.ui.screens

import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.ktor.client.plugins.cookies.CookiesStorage
import io.ktor.http.Cookie
import io.ktor.http.Url
import kotlinx.coroutines.suspendCancellableCoroutine
import wordperch.client.KeyValueStore
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.ui.tokens.Device
import kotlin.coroutines.resume
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.web_push_route
import wordperch.ui.screens.resources.web_push_unavailable
import wordperch.ui.screens.i18n.tr

/**
 * A desktop or mobile browser, served by the WordPerch server itself (same origin as the API).
 *
 * Device follows the window's width in CSS pixels, which Compose for Web uses as dp:
 * below 600 the phone layout (also kept on a rotated phone), up to 1100 the tablet layout,
 * 1100 and wider the WEB tokens (the prototype's 1440-wide web boards: the tablet layout with wider
 * margins and larger type). It changes as the window is resized, and the theme follows it.
 */
class WebPlatform : Platform {
    private var layout by mutableStateOf(deviceFor(innerWidth(), phoneScreen()))

    init {
        onResize { layout = deviceFor(innerWidth(), phoneScreen()) }
    }

    override val device: Device get() = layout
    override val systemReduceMotion: Boolean get() = motionReduced()
    override fun watchMotion(changed: () -> Unit): () -> Unit = listenForMotion(changed)
    override fun watchVisibility(changed: (Boolean) -> Unit): () -> Unit = listenForVisibility(changed)

    /** The server that served this page: the browser's own origin plus any base path before /reader/. */
    val server: String = apiBase()
    private val personal = attachAccounts()
    override fun accounts(server: String, reader: String) = personal?.takeIf { server == this.server }?.forReader(reader)

    override val store: KeyValueStore = object : SharedQueueStore {
        override suspend fun <T> withQueueLock(action: () -> T): T = suspendCancellableCoroutine { pending ->
            withBrowserQueueLock({ if (pending.isActive) pending.resumeWith(runCatching(action)) },
                { if (pending.isActive) pending.resumeWith(Result.failure(QueueUnavailable())) })
        }
        override fun readQueue(key: String): String? = queueGet("wordperch.$key")
        override suspend fun <T> sendInTurn(kind: String, send: suspend () -> T): T {
            var release: (() -> Unit)? = null
            try {
                suspendCancellableCoroutine<Unit> { pending ->
                    queueTurn(kind, { unlock ->
                        if (!pending.isActive) unlock() else {
                            release = unlock
                            pending.resume(Unit)
                        }
                    }, { if (pending.isActive) pending.resumeWith(Result.failure(QueueUnavailable())) })
                }
                return send()
            } finally { release?.invoke() }
        }
        override fun watchQueues(changed: (String) -> Unit): () -> Unit {
            val unsubscribe = watchStorage(changed)
            return { unsubscribe() }
        }
        // The server is the one this page came from; it is never typed or forgotten here.
        override fun get(key: String) = if (key == "server") server else storageGet("wordperch.$key")
        override fun put(key: String, value: String) { if (key != "server") storagePut("wordperch.$key", value) }
        override fun remove(key: String) { if (key != "server") storageRemove("wordperch.$key") }
    }

    override val deviceName: String = browserName().take(64)
    override val timeZone: String get() = browserTimeZone()
    override fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): androidx.compose.ui.text.font.Font =
        androidx.compose.ui.text.platform.Font(id, data, androidx.compose.ui.text.font.FontWeight(weight),
            if (italic) androidx.compose.ui.text.font.FontStyle.Italic else androidx.compose.ui.text.font.FontStyle.Normal)

    override val canPickFiles: Boolean get() = true

    /** Saved books go in IndexedDB, which holds far more than local storage; those kept there before move over (#93). */
    override val files: FileStore by lazy { IndexedFiles(StoreFiles(store)) }

    override suspend fun pickFile(accept: String): ByteArray? = kotlinx.coroutines.suspendCancellableCoroutine { k ->
        chooseFile(accept) { data -> if (k.isActive) k.resumeWith(Result.success(data?.let { kotlin.io.encoding.Base64.decode(it) })) }
    }

    override fun share(text: String): Shared = when (shareText(text)) { 1 -> Shared.SHARED; 2 -> Shared.COPIED; else -> Shared.NONE }
    override val canShareImages: Boolean get() = true
    override fun encodePng(image: androidx.compose.ui.graphics.ImageBitmap): ByteArray? =
        org.jetbrains.skia.Image.makeFromBitmap(image.asSkiaBitmap()).encodeToData(org.jetbrains.skia.EncodedImageFormat.PNG)?.bytes
    // The browser's share sheet when it takes files; otherwise the picture downloads.
    @OptIn(kotlin.io.encoding.ExperimentalEncodingApi::class)
    override fun shareImage(png: ByteArray, text: String): Shared =
        if (sharePicture(kotlin.io.encoding.Base64.encode(png), text) >= 0) Shared.SHARED else Shared.NONE

    override fun keepScreenOn(on: Boolean) = screenWakeLock(on)

    override fun openUrl(url: String) {
        if (url.startsWith("https://") || url.startsWith("http://")) openWindow(url)
    }

    override val canBrowserSignIn: Boolean get() = true
    override fun navigate(url: String) {
        if (url.startsWith("https://") || url.startsWith("http://")) assignLocation(url)
    }

    override val canListen: Boolean get() = hasRecognition()

    override suspend fun listen(): String? = suspendCancellableCoroutine { done ->
        val recognition = startRecognition { heard -> if (done.isActive) done.resume(heard) }
        done.invokeOnCancellation { abortRecognition(recognition) }
    }

    override val speaker: Speaker? by lazy { if (hasSynthesis()) WebSpeaker() else null }
    override fun voiceAudio() = WebVoiceAudio()

    // Alerts through the browser's own notifications, while the WordPerch tab is open.
    override val canAlert: Boolean get() = hasAlerts()
    override suspend fun allowAlerts(): Boolean = alertsAllowed() || suspendCancellableCoroutine { done -> askAlerts { done.resume(it) } }
    override fun alert(id: String, title: String, body: String) = showAlert(id, title, body)
    override fun utcOffsetMinutes(): Int = utcOffset()
    override fun zoneId(): String = zoneName()
    // While the tab is closed: Web Push through the browser's own push service, shown by sw.js.
    override val push: PushChannel? = if (hasPush()) WebPushChannel else null

    /** The browser keeps the session cookies itself, HttpOnly and same-origin: the client never sees or sets them. */
    override fun client(server: String, cookies: StoredCookies): WordPerchClient = WordPerchClient(server, BrowserCookies)

    companion object {
        fun deviceFor(width: Int, phone: Boolean = false): Device = when {
            width < 600 || (phone && width < 1100) -> Device.PHONE
            width < 1100 -> Device.TABLET
            else -> Device.WEB
        }
    }
}

/**
 * Hands every cookie to the browser. A page may not set a Cookie header nor read Set-Cookie, so the
 * client keeps nothing; fetch sends the session cookie itself on same-origin requests.
 */
private object BrowserCookies : CookiesStorage {
    override suspend fun get(requestUrl: Url): List<Cookie> = emptyList()
    override suspend fun addCookie(requestUrl: Url, cookie: Cookie) = Unit
    override fun close() = Unit
}

private fun motionReduced(): Boolean = js("window.matchMedia('(prefers-reduced-motion: reduce)').matches")
private fun listenForMotion(changed: () -> Unit): () -> Unit = js("""{
    const query = window.matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => changed();
    query.addEventListener('change', update);
    window.addEventListener('pageshow', update);
    return () => {
        query.removeEventListener('change', update);
        window.removeEventListener('pageshow', update);
    };
}""")

// A hidden tab or a page put in the back-forward cache counts as the background.
private fun listenForVisibility(changed: (Boolean) -> Unit): () -> Unit = js("""{
    const update = () => changed(document.visibilityState === 'visible');
    const hide = () => changed(false);
    document.addEventListener('visibilitychange', update);
    window.addEventListener('pagehide', hide);
    return () => {
        document.removeEventListener('visibilitychange', update);
        window.removeEventListener('pagehide', hide);
    };
}""")

// A browser lets go of a screen wake lock whenever the page is hidden, so it is asked for again on return.
// Where the Screen Wake Lock API is missing or refused, the device's own timeout applies.
private fun screenWakeLock(on: Boolean): Unit = js("""{
    const state = window.wordperchWake || (window.wordperchWake = { on: false, lock: null, listening: false });
    state.on = on;
    const request = () => {
        if (!state.on || state.lock || document.visibilityState !== 'visible' || !navigator.wakeLock) return;
        navigator.wakeLock.request('screen').then(lock => {
            if (!state.on) { lock.release().catch(() => {}); return; }
            state.lock = lock;
            lock.addEventListener('release', () => { if (state.lock === lock) state.lock = null; });
        }).catch(() => {});
    };
    if (!state.listening) {
        state.listening = true;
        document.addEventListener('visibilitychange', request);
    }
    if (on) request();
    else if (state.lock) { const lock = state.lock; state.lock = null; lock.release().catch(() => {}); }
}""")

private fun innerWidth(): Int = js("window.innerWidth")
private fun browserTimeZone(): String = js("Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC'")
// The physical screen's short edge stays stable when a tablet's keyboard reduces its viewport.
private fun phoneScreen(): Boolean = js("""
    (navigator.maxTouchPoints > 0 || window.matchMedia('(pointer: coarse)').matches) &&
        Math.min(screen.width, screen.height) > 0 && Math.min(screen.width, screen.height) < 600
""")
/** Opens the browser's file chooser and hands back the chosen file as base64, or null when it's closed. */
private fun chooseFile(accept: String, done: (String?) -> Unit): Unit = js("""{
    const input = document.createElement('input');
    input.type = 'file'; input.accept = accept; input.style.display = 'none';
    let settled = false;
    const finish = (v) => { if (!settled) { settled = true; input.remove(); done(v); } };
    input.addEventListener('cancel', () => finish(null));
    input.addEventListener('change', () => {
        const file = input.files && input.files[0];
        if (!file || file.size > 32 * 1024 * 1024) { finish(null); return; }
        const reader = new FileReader();
        reader.onload = () => { const s = String(reader.result); finish(s.substring(s.indexOf(',') + 1)); };
        reader.onerror = () => finish(null);
        reader.readAsDataURL(file);
    });
    document.body.appendChild(input);
    input.click();
}""")
private fun onResize(block: () -> Unit): Unit = js("window.addEventListener('resize', () => block())")

private fun apiBase(): String = js(
    """{
    // The app is served at <base>/reader/; the API sits beside it at <base>/api.
    const path = location.pathname;
    const at = path.lastIndexOf('/reader/');
    return location.origin + (at > 0 ? path.substring(0, at) : '');
}""",
)

// A lock prevents concurrent callbacks, but a second renderer can still see an older localStorage
// snapshot. Write the sequence after the queue, and verify it before the next read/modify/write.
// The same IndexedDB store coordinates secure tabs and tabs without Web Locks. It holds one number,
// never account identifiers, grades or note text.
private fun withBrowserQueueLock(work: () -> Unit, unavailable: () -> Unit): Unit = js("""{
    const marker = "wordperch.offline.sequence";
    const acquire = () => new Promise((resolve, reject) => {
        const open = indexedDB.open("wordperch.offline.lock", 1);
        open.onupgradeneeded = () => open.result.createObjectStore("lock");
        let cancelled = false;
        open.onerror = open.onblocked = () => { cancelled = true; reject(); };
        open.onsuccess = () => {
            const db = open.result;
            if (cancelled) { db.close(); return; }
            const enter = attempt => {
                try {
                    const tx = db.transaction("lock", "readwrite");
                    const store = tx.objectStore("lock");
                    const read = store.get("sequence");
                    let stale = false;
                    tx.onabort = () => { db.close(); reject(); };
                    tx.oncomplete = () => {
                        if (stale && attempt < 8) {
                            setTimeout(() => enter(attempt + 1), Math.min(64, 1 << attempt));
                            return;
                        }
                        db.close();
                        if (stale) reject();
                        else resolve();
                    };
                    read.onsuccess = () => {
                        try {
                            const committed = read.result || 0;
                            const visible = Number(localStorage.getItem(marker));
                            if (!Number.isSafeInteger(visible) || !Number.isSafeInteger(committed)) {
                                tx.abort();
                                return;
                            }
                            if (visible < committed) {
                                stale = true;
                                return;
                            }
                            // Reserve a fixed-width slot before invoking the synchronous mutation.
                            // A tab closed after writing its marker can be ahead of the database.
                            if (visible === 0) localStorage.setItem(marker, "0000000000000000");
                            const next = visible + 1;
                            store.put(next, "sequence");
                            work();
                            localStorage.setItem(marker, String(next).padStart(16, "0"));
                        } catch (error) { tx.abort(); }
                    };
                } catch (error) { db.close(); reject(); }
            };
            enter(0);
        };
    });
    try {
        const access = navigator.locks && navigator.locks.request
            ? navigator.locks.request("wordperch.offline", acquire)
            : acquire();
        access.catch(() => unavailable());
    } catch (error) { unavailable(); }
}""")

private fun queueGet(key: String): String? = js("localStorage.getItem(key)")
private fun queueTurn(kind: String, granted: (() -> Unit) -> Unit, failed: () -> Unit): Unit = js("""{
    try {
        if (!navigator.locks || !navigator.locks.request) {
            granted(() => {});
            return;
        }
        navigator.locks.request("wordperch.send." + kind, () => new Promise(resolve => {
            granted(() => resolve());
        })).catch(() => failed());
    } catch (e) { failed(); }
}""")

private fun watchStorage(changed: (String) -> Unit): () -> Unit = js("""{
    const update = event => {
        if (event.key === null) changed("");
        else if (/^wordperch[.](cards|notes)[.]waiting([.]|$)/.test(event.key)) {
            changed(event.key.slice("wordperch.".length));
        }
    };
    const resume = () => changed("");
    window.addEventListener("storage", update);
    window.addEventListener("online", resume);
    window.addEventListener("pageshow", resume);
    return () => {
        window.removeEventListener("storage", update);
        window.removeEventListener("online", resume);
        window.removeEventListener("pageshow", resume);
    };
}""")

private fun storageGet(key: String): String? = js("{ try { return localStorage.getItem(key); } catch (e) { return null; } }")
private fun storagePut(key: String, value: String): Unit = js("{ try { localStorage.setItem(key, value); } catch (e) {} }")
private fun storageRemove(key: String): Unit = js("{ try { localStorage.removeItem(key); } catch (e) {} }")

/** The browser's share sheet where there is one, else the clipboard. */
private fun shareText(text: String): Int = js(
    "{ try { if (navigator.share) { navigator.share({ text: text }).catch(() => {}); return 1; } if (navigator.clipboard) { navigator.clipboard.writeText(text); return 2; } } catch (e) {} return 0; }" // i18n-ignore: JavaScript
)

private fun sharePicture(base64: String, text: String): Int = js(
    """{
    try {
        const raw = atob(base64);
        const bytes = new Uint8Array(raw.length);
        for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
        const file = new File([bytes], 'quote.png', { type: 'image/png' });
        if (navigator.canShare && navigator.canShare({ files: [file] })) { navigator.share({ files: [file], text: text }).catch(() => {}); return 1; }
        const a = document.createElement('a');
        a.href = URL.createObjectURL(file); a.download = 'quote.png';
        document.body.appendChild(a); a.click(); a.remove();
        setTimeout(() => URL.revokeObjectURL(a.href), 10000);
        return 0;
    } catch (e) { return -1; }
}""",
)

private fun openWindow(url: String): Unit = js("{ window.open(url, '_blank', 'noopener,noreferrer'); }")

/** "Chrome on macOS", "Firefox on Windows" and the like, for the devices list. */
private fun browserName(): String = js(
    """{
    const ua = navigator.userAgent;
    const browser = /Edg\//.test(ua) ? 'Edge' : /Firefox\//.test(ua) ? 'Firefox' : /OPR\//.test(ua) ? 'Opera'
        : /Chrome\//.test(ua) ? 'Chrome' : /Safari\//.test(ua) ? 'Safari' : 'Web browser';
    const os = /iPhone/.test(ua) ? 'iPhone' : /iPad/.test(ua) ? 'iPad' : /Android/.test(ua) ? 'Android'
        : /Mac OS X/.test(ua) ? 'macOS' : /Windows/.test(ua) ? 'Windows' : /CrOS/.test(ua) ? 'ChromeOS' : /Linux/.test(ua) ? 'Linux' : '';
    return os ? browser + ' on ' + os : browser;
}""",
)

private fun hasAlerts(): Boolean = js("typeof Notification === 'function'")
private fun alertsAllowed(): Boolean = js("typeof Notification === 'function' && Notification.permission === 'granted'")
private fun askAlerts(done: (Boolean) -> Unit): Unit = js("{ Notification.requestPermission().then(p => done(p === 'granted'), () => done(false)); }")
// Through the service worker where there is one (Chrome on Android allows no other way), else a page notification.
private fun showAlert(tag: String, title: String, body: String): Unit = js("""{ try {
  if (navigator.serviceWorker && navigator.serviceWorker.controller) navigator.serviceWorker.ready.then(r => r.showNotification(title, { body: body, tag: tag })).catch(() => {});
  else new Notification(title, { body: body, tag: tag });
} catch (e) {} }""")
private fun hasPush(): Boolean = js("window.isSecureContext === true && 'serviceWorker' in navigator && 'PushManager' in window && typeof Notification === 'function'")

/**
 * Subscribes with the server's key, replacing a subscription made with another key, and hands back
 * {"endpoint","p256dh","auth"} as JSON, or null when the browser can't or the reader refused.
 */
private fun pushSubscribe(key: String, done: (String?) -> Unit): Unit = js("""{ (async () => {
  if (Notification.permission !== 'granted') return null;
  const reg = await navigator.serviceWorker.register('sw.js', { scope: './' });
  await navigator.serviceWorker.ready;
  const b64 = key.replace(/-/g, '+').replace(/_/g, '/');
  const raw = atob(b64 + '==='.slice((b64.length + 3) % 4));
  const bytes = Uint8Array.from(raw, c => c.charCodeAt(0));
  let sub = await reg.pushManager.getSubscription();
  if (sub) {
    const had = sub.options && sub.options.applicationServerKey ? new Uint8Array(sub.options.applicationServerKey) : null;
    if (!had || had.length !== bytes.length || had.some((v, i) => v !== bytes[i])) { await sub.unsubscribe(); sub = null; }
  }
  if (!sub) sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytes });
  const j = sub.toJSON();
  return JSON.stringify({ endpoint: j.endpoint, p256dh: j.keys.p256dh, auth: j.keys.auth });
})().then(r => done(r), () => done(null)); }""")
private fun pushUnsubscribe(done: () -> Unit): Unit = js("""{ (async () => {
  const reg = await navigator.serviceWorker.getRegistration('./');
  const sub = reg ? await reg.pushManager.getSubscription() : null;
  if (sub) await sub.unsubscribe();
})().then(() => done(), () => done()); }""")

private object WebPushChannel : PushChannel {
    override val route: String get() = tr(Res.string.web_push_route)
    override val unavailableHint: String get() = tr(Res.string.web_push_unavailable)
    override suspend fun subscribe(config: wordperch.client.PushConfig): PushEndpoint? {
        val json = suspendCancellableCoroutine<String?> { done -> pushSubscribe(config.webPushKey) { if (done.isActive) done.resume(it) } } ?: return null
        val o = kotlinx.serialization.json.Json.parseToJsonElement(json) as? kotlinx.serialization.json.JsonObject ?: return null
        fun f(k: String) = (o[k] as? kotlinx.serialization.json.JsonPrimitive)?.content
        return PushEndpoint("webpush", f("endpoint") ?: return null, f("p256dh"), f("auth"))
    }
    override suspend fun unsubscribe() = suspendCancellableCoroutine { done -> pushUnsubscribe { if (done.isActive) done.resume(Unit) } }
}
private fun utcOffset(): Int = js("-new Date().getTimezoneOffset()")
private fun zoneName(): String = js("Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC'")
private fun hasRecognition(): Boolean = js("typeof window.SpeechRecognition === 'function' || typeof window.webkitSpeechRecognition === 'function'")
private fun hasSynthesis(): Boolean = js("typeof window.speechSynthesis === 'object' && typeof window.SpeechSynthesisUtterance === 'function'")

/** Starts the browser's speech recognition once; [done] gets what was heard, or null. */
private fun startRecognition(done: (String?) -> Unit): JsAny = js(
    """{
    const R = window.SpeechRecognition || window.webkitSpeechRecognition;
    const r = new R();
    r.lang = navigator.language || 'en-US';
    r.interimResults = false;
    r.maxAlternatives = 1;
    let said = null;
    let ended = false;
    r.onresult = (e) => { if (e.results.length > 0 && e.results[0].length > 0) said = e.results[0][0].transcript; };
    r.onend = () => { if (!ended) { ended = true; done(said); } };
    r.onerror = () => { if (!ended) { ended = true; done(null); } };
    try { r.start(); } catch (e) { ended = true; done(null); }
    return r;
}""",
)

private fun abortRecognition(recognition: JsAny): Unit = js("{ try { recognition.abort(); } catch (e) {} }")

private fun assignLocation(url: String): Unit = js("location.assign(url)")
