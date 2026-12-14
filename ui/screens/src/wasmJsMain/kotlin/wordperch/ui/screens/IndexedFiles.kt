package wordperch.ui.screens

import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine

/**
 * Books kept in the browser's IndexedDB (#93), which holds far more than local storage's few megabytes. IndexedDB
 * answers later, so [read] knows only a write still on its way and what local storage still holds; [load] and [store]
 * wait for the database. Books an older version kept in local storage move here the first time they're loaded.
 */
internal class IndexedFiles(private val legacy: FileStore) : FileStore {
    /** Writes not yet confirmed, so a read straight after a write sees it. */
    private val pending = HashMap<String, String>()

    /** A write still on its way, or a book an older version kept in local storage; IndexedDB itself needs [load]. */
    override fun read(name: String): String? = pending[name] ?: legacy.read(name)

    override fun write(name: String, text: String): Boolean {
        if (!idbAvailable()) return legacy.write(name, text)
        pending[name] = text
        idbPut(name, text) { if (pending[name] === text) pending.remove(name) }
        return true
    }

    override fun delete(name: String) {
        pending.remove(name)
        idbDelete(name)
        legacy.delete(name)
    }

    override suspend fun load(name: String): String? {
        pending[name]?.let { return it }
        if (!idbAvailable()) return legacy.read(name)
        val found = suspendCancellableCoroutine<String?> { done -> idbGet(name) { if (done.isActive) done.resume(it) } }
        if (found != null) return found
        // Kept by an older version in local storage: move it here, then free local storage.
        val old = legacy.read(name) ?: return null
        if (store(name, old)) legacy.delete(name)
        return old
    }

    override suspend fun store(name: String, text: String): Boolean {
        // A browser without IndexedDB (some private windows) keeps the few books local storage holds.
        if (!idbAvailable()) return legacy.write(name, text)
        pending[name] = text
        val stored = suspendCancellableCoroutine<Boolean> { done -> idbPut(name, text) { ok -> if (done.isActive) done.resume(ok) } }
        if (pending[name] === text) pending.remove(name)
        return stored
    }
}

private fun idbAvailable(): Boolean = js("{ try { return typeof indexedDB !== 'undefined' && indexedDB !== null; } catch (e) { return false; } }")

// One object store of text values keyed by name. Every call opens the database; the browser keeps it open cheaply.
private fun idbGet(name: String, done: (String?) -> Unit): Unit = js("""{
    try {
        const open = indexedDB.open("wordperch.books", 1);
        open.onupgradeneeded = () => open.result.createObjectStore("files");
        open.onerror = () => done(null);
        open.onsuccess = () => {
            try {
                const get = open.result.transaction("files", "readonly").objectStore("files").get(name);
                get.onsuccess = () => done(typeof get.result === "string" ? get.result : null);
                get.onerror = () => done(null);
            } catch (e) { done(null); }
        };
    } catch (e) { done(null); }
}""")

private fun idbPut(name: String, text: String, done: (Boolean) -> Unit): Unit = js("""{
    try {
        const open = indexedDB.open("wordperch.books", 1);
        open.onupgradeneeded = () => open.result.createObjectStore("files");
        open.onerror = () => done(false);
        open.onsuccess = () => {
            try {
                const tx = open.result.transaction("files", "readwrite");
                tx.objectStore("files").put(text, name);
                tx.oncomplete = () => done(true);
                tx.onerror = () => done(false);
                tx.onabort = () => done(false);
            } catch (e) { done(false); }
        };
    } catch (e) { done(false); }
}""")

private fun idbDelete(name: String): Unit = js("""{
    try {
        const open = indexedDB.open("wordperch.books", 1);
        open.onupgradeneeded = () => open.result.createObjectStore("files");
        open.onsuccess = () => { try { open.result.transaction("files", "readwrite").objectStore("files").delete(name); } catch (e) {} };
    } catch (e) {}
}""")
