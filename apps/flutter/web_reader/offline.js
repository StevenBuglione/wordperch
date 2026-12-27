// Same lock, sequence and transaction boundary as the shipping Wasm client.
// Only the sequence number is written to this coordination database.
// The mutation callback must remain synchronous. Never hold it over fetch.
window.wordperchQueues = (() => {
  const marker = "wordperch.offline.sequence";
  const patience = 2000, step = 64, moment = 500;
  // The count in the database when this page opened. A crash ends every page, so a count that
  // has grown since then was written in this same run of the browser, and its page storage is on
  // its way here: wait for it, and refuse if it doesn't come. A count nobody has touched since,
  // still missing after re-reading for a while, is one page storage lost when the browser crashed.
  let opened = null;

  function acquire(work) {
    return new Promise((resolve, reject) => {
        const open = indexedDB.open("wordperch.offline.lock", 1);
        open.onupgradeneeded = () => open.result.createObjectStore("lock");
        let cancelled = false;
        open.onerror = open.onblocked = () => { cancelled = true; reject(); };
        open.onsuccess = () => {
            const db = open.result;
            if (cancelled) { db.close(); return; }
            // Only time this page was awake counts: a sleeping page hears about other pages late, so one
            // pause never counts for more than a moment, however long it took. Hidden tabs pause for a second.
            let waited = 0;
            const enter = attempt => {
                try {
                    const tx = db.transaction("lock", "readwrite");
                    const store = tx.objectStore("lock");
                    const read = store.get("sequence");
                    let stale = false;
                    tx.onabort = () => { db.close(); reject(); };
                    tx.oncomplete = () => {
                        if (stale) {
                            const pause = Math.min(step, 1 << attempt);
                            const since = performance.now();
                            setTimeout(() => {
                                waited += Math.min(moment, performance.now() - since);
                                enter(attempt + 1);
                            }, pause);
                            return;
                        }
                        db.close();
                        resolve();
                    };
                    read.onsuccess = () => {
                        try {
                            const committed = read.result || 0;
                            opened ??= committed;
                            const visible = Number(localStorage.getItem(marker));
                            if (!Number.isSafeInteger(visible) || !Number.isSafeInteger(committed)) {
                                tx.abort();
                                return;
                            }
                            if (visible < committed) {
                                if (waited < patience) {
                                    stale = true;
                                    return;
                                }
                                if (committed !== opened) {
                                    tx.abort();
                                    return;
                                }
                            }
                            // Reserve a fixed-width slot before invoking the synchronous mutation.
                            // A tab closed after writing its marker can be ahead of the database.
                            if (visible === 0) localStorage.setItem(marker, "0000000000000000");
                            const next = Math.max(visible, committed) + 1;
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
  }

  function lock(work) {
    return navigator.locks?.request
      ? navigator.locks.request("wordperch.offline", () => acquire(work))
      : acquire(work);
  }

  // Look at the count at once, and mend a lost one before the reader has anything to save.
  try {
    const open = indexedDB.open("wordperch.offline.lock", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("lock");
    open.onerror = () => {};
    open.onsuccess = () => {
      const db = open.result;
      try {
        const read = db.transaction("lock").objectStore("lock").get("sequence");
        read.onsuccess = () => {
          opened ??= read.result || 0;
          db.close();
          try {
            if (Number(localStorage.getItem(marker)) < read.result) lock(() => {}).catch(() => {});
          } catch (_) { /* No site data here: the same. */ }
        };
        read.onerror = () => db.close();
      } catch (_) { db.close(); }
    };
  } catch (_) { /* Saving says so when the reader tries. */ }

  return Object.freeze({
    lock,
    send(kind, work) {
      return navigator.locks?.request
        ? navigator.locks.request("wordperch.send." + kind, () => work())
        : work();
    }
  });
})();
