// Same lock, sequence and transaction boundary as the shipping Wasm client.
// Only the sequence number is written to this coordination database.
// The mutation callback must remain synchronous. Never hold it over fetch.
window.wordperchQueues = Object.freeze({
  lock(work) {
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
    return navigator.locks?.request
      ? navigator.locks.request("wordperch.offline", acquire)
      : acquire();
  },
  send(kind, work) {
    return navigator.locks?.request
      ? navigator.locks.request("wordperch.send." + kind, () => work())
      : work();
  }
});
