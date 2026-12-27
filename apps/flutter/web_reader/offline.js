// One lock for everything the reader keeps, shared with the builds before 297: the same database,
// sequence and transaction. What must outlive a crash is kept in this database beside the sequence,
// in the same transaction, and copied to page storage for those older builds.
// The work must remain synchronous. Never hold it over fetch.
window.wordperchQueues = (() => {
  const marker = "wordperch.offline.sequence";
  const patience = 2000, step = 64, moment = 500;
  // The count in the database when this page opened. A crash ends every page, so a count that
  // has grown since then was written in this same run of the browser, and its page storage is on
  // its way here: wait for it, and refuse if it doesn't come. A count nobody has touched since,
  // still missing after re-reading for a while, is one page storage lost when the browser crashed.
  let opened = null;

  class NoDatabase extends Error {}

  // Some browsers now and then never answer when a database is opened. After six moments awake that
  // counts as no database. Until it answers again, further tries wait only briefly: many queue up.
  // Each database has a limit of its own.
  function answerLimit() {
    let silent = false;
    return (open, giveUp) => {
      let left = silent ? 1 : 6;
      const pause = silent ? 100 : moment;
      open.addEventListener("success", () => { silent = false; });
      const look = () => {
        if (open.readyState === "done") return;
        if (--left > 0) { setTimeout(look, pause); return; }
        silent = true;
        giveUp();
      };
      setTimeout(look, pause);
    };
  }
  const mustAnswer = answerLimit();

  // [work] gets the entries of the database and whether an older build has written since they were
  // kept here. It answers with entries to put and copies for page storage. [counted] work changes
  // page storage itself, so it also moves the sequence that tells other tabs to wait for it.
  function acquire(work, counted) {
    return new Promise((resolve, reject) => {
        let open;
        try {
            open = indexedDB.open("wordperch.offline.lock", 1);
        } catch (_) { reject(new NoDatabase()); return; }
        open.onupgradeneeded = () => open.result.createObjectStore("lock");
        let cancelled = false;
        open.onerror = open.onblocked = () => { cancelled = true; reject(new NoDatabase()); };
        mustAnswer(open, open.onerror);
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
                    const names = store.getAllKeys(), read = store.getAll();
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
                            const held = new Map(names.result.map((name, i) => [name, read.result[i]]));
                            const committed = held.get("sequence") || 0;
                            opened ??= committed;
                            const visible = Number(localStorage.getItem(marker));
                            const foreign = held.get("seen") !== committed || visible > committed;
                            if (!Number.isSafeInteger(visible) || !Number.isSafeInteger(committed)) {
                                tx.abort();
                                return;
                            }
                            if (visible < committed && (counted || foreign)) {
                                if (waited < patience) {
                                    stale = true;
                                    return;
                                }
                                if (committed !== opened) {
                                    tx.abort();
                                    return;
                                }
                            }
                            const moves = counted || visible !== committed;
                            // Reserve a fixed-width slot before invoking the synchronous mutation.
                            // A tab closed after writing its marker can be ahead of the database.
                            if (moves && visible === 0) localStorage.setItem(marker, "0000000000000000");
                            const entries = [];
                            for (const [name, value] of held) {
                                if (name.startsWith("entry:") || name === "copied") entries.push(name, String(value));
                            }
                            const answer = work(entries, foreign);
                            const next = moves ? Math.max(visible, committed) + 1 : committed;
                            if (moves) store.put(next, "sequence");
                            if (answer || !foreign) store.put(next, "seen");
                            let last = null;
                            const put = answer?.put ?? [], copy = answer?.copy ?? [];
                            for (let i = 0; i < put.length; i += 2) {
                                last = put[i + 1] === null ? store.delete(put[i]) : store.put(put[i + 1], put[i]);
                            }
                            const finish = () => {
                                try {
                                    for (let i = 0; i < copy.length; i += 2) {
                                        if (copy[i + 1] === null) localStorage.removeItem(copy[i]);
                                        else localStorage.setItem(copy[i], copy[i + 1]);
                                    }
                                } catch (_) { /* No room for the copy. The next turn tries it again. */ }
                            };
                            if (last) last.onsuccess = finish;
                            else finish();
                            if (moves) localStorage.setItem(marker, String(next).padStart(16, "0"));
                        } catch (error) { tx.abort(); }
                    };
                } catch (error) { db.close(); reject(); }
            };
            enter(0);
        };
    });
  }

  function inTurn(work) {
    return navigator.locks?.request ? navigator.locks.request("wordperch.offline", work) : work();
  }

  function lock(work) {
    return inTurn(() => acquire(() => { work(); }, true));
  }

  // Without a database, as in some private windows, the work changes page storage alone.
  function turn(work, counted, alone) {
    return inTurn(() => acquire(work, counted).catch(error => {
      if (!(error instanceof NoDatabase)) throw error;
      alone();
    }));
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
    turn,
    answerLimit,
    send(kind, work) {
      return navigator.locks?.request
        ? navigator.locks.request("wordperch.send." + kind, () => work())
        : work();
    }
  });
})();
