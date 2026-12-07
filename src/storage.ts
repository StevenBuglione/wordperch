import { indexedStore } from './indexed-store'

const access = indexedStore('flowread', 'files')

export const cached = {
  remove: (id: string) => access('readwrite', store => store.delete(id)),
  read: <T>(id: string) => access<T>('readonly', store => store.get(id)),
  write: (id: string, data: unknown) => access('readwrite', store => store.put(data, id)),
}
