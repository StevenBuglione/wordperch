// WebKit can abort a live IndexedDB transaction when the phone locks. Each retry
// opens a fresh connection, replays one atomic operation and waits for commit.
export function isInterruptedStorage(error: unknown): boolean {
  if (!error || typeof error !== 'object') return false
  const {name, message} = error as {name?: string; message?: string}
  return ['AbortError', 'UnknownError', 'InvalidStateError', 'TransactionInactiveError'].includes(name ?? '') ||
    /without an in-progress transaction|connection to indexed database server lost|storage interrupted/i.test(message ?? '')
}

export function indexedStore(name: string, storeName: string, options?: IDBObjectStoreParameters) {
  function once<T>(mode: IDBTransactionMode, operation: (store: IDBObjectStore) => IDBRequest<T>) {
    return new Promise<T>((resolve, reject) => {
      const opening = indexedDB.open(name, 1)
      opening.onupgradeneeded = () => opening.result.createObjectStore(storeName, options)
      opening.onerror = () => reject(opening.error)
      opening.onsuccess = () => {
        const db = opening.result
        db.onversionchange = () => db.close()
        try {
          const transaction = db.transaction(storeName, mode)
          const request = operation(transaction.objectStore(storeName))
          transaction.oncomplete = () => { db.close(); resolve(request.result) }
          transaction.onabort = () => { db.close(); reject(transaction.error ?? new DOMException('Storage interrupted', 'AbortError')) }
        } catch (error) { db.close(); reject(error) }
      }
    })
  }
  return async function run<T>(mode: IDBTransactionMode, operation: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
    for (let attempt = 0; ; attempt++) {
      try { return await once(mode, operation) }
      catch (error) {
        if (attempt >= 3 || !isInterruptedStorage(error)) throw error
        await new Promise(resolve => setTimeout(resolve, [80, 250, 800][attempt]))
      }
    }
  }
}
