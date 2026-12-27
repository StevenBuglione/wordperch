// Existing Wasm clients store UTF-8 JSON and Base64 strings in this database.
// Resolve writes only when the transaction commits. A failed legacy import
// must leave the original item available in localStorage.
(() => {
  const mustAnswer = wordperchQueues.answerLimit();

  function access(name, mode, value) {
    return new Promise((resolve, reject) => {
      const open = indexedDB.open('wordperch.books', 1);
      let cancelled = false;
      open.onupgradeneeded = () => open.result.createObjectStore('files');
      open.onblocked = open.onerror = () => { cancelled = true; reject(); };
      // Without a limit a silent database would keep a book on "Loading…". Once refused, it comes from the server.
      mustAnswer(open, open.onerror);
      open.onsuccess = () => {
        const db = open.result;
        if (cancelled) { db.close(); return; }
        try {
          const tx = db.transaction('files', mode === 'get' ? 'readonly' : 'readwrite');
          const files = tx.objectStore('files');
          const request = mode === 'put' ? files.put(value, name)
            : mode === 'delete' ? files.delete(name) : files.get(name);
          tx.onabort = () => { db.close(); reject(); };
          tx.oncomplete = () => {
            db.close();
            resolve(mode === 'get' ? request.result ?? null : null);
          };
        } catch (error) { db.close(); reject(error); }
      };
    });
  }

  window.wordperchBookFile = async (name, mode, value) => {
    const legacy = 'wordperch.file.' + name;
    if (typeof indexedDB === 'undefined' || !indexedDB) {
      if (mode === 'get') return localStorage.getItem(legacy);
      if (mode === 'put') localStorage.setItem(legacy, value);
      else localStorage.removeItem(legacy);
      return null;
    }
    const saved = await access(name, mode, value);
    if (mode !== 'get') {
      localStorage.removeItem(legacy);
      return null;
    }
    if (saved !== null) return saved;
    const old = localStorage.getItem(legacy);
    if (old !== null) {
      try {
        await access(name, 'put', old);
        if (localStorage.getItem(legacy) === old) localStorage.removeItem(legacy);
      } catch (_) { /* Still readable from the old copy. */ }
    }
    return old;
  };
})();
