function open() {
  return new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open('flowread', 1)
    request.onupgradeneeded = () => request.result.createObjectStore('files')
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

async function access<T>(mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest<T>) {
  const db = await open()
  try {
    return await new Promise<T>((resolve, reject) => {
      const tx = db.transaction('files', mode)
      const request = action(tx.objectStore('files'))
      tx.oncomplete = () => resolve(request.result)
      tx.onabort = () => reject(tx.error)
      tx.onerror = () => reject(tx.error)
    })
  } finally {
    db.close()
  }
}

export const cached = {
  read: <T>(id: string) => access<T>('readonly', store => store.get(id)),
  write: (id: string, data: unknown) => access('readwrite', store => store.put(data, id)),
}
