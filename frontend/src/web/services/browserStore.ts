import localforage from 'localforage'

import type {
  BrowserHistoryItem,
  LocalHistoryStore,
  LocalSessionStore,
  WebSession,
} from '../types'
import { createId } from './id'

const HISTORY_KEY = 'web-history'
const SESSION_KEY = 'web-session'
const DEVICE_ID_KEY = 'web-device-id'

const storage = localforage.createInstance({
  name: 'localShare',
  storeName: 'web_workspace',
})

export const browserHistoryStore: LocalHistoryStore = {
  async list() {
    return (await storage.getItem<BrowserHistoryItem[]>(HISTORY_KEY)) ?? []
  },

  async put(item) {
    const current = await browserHistoryStore.list()
    const next = [item, ...current.filter((entry) => entry.id !== item.id)]
    await storage.setItem(HISTORY_KEY, next)
  },

  async remove(id) {
    const current = await browserHistoryStore.list()
    await storage.setItem(
      HISTORY_KEY,
      current.filter((entry) => entry.id !== id),
    )
  },

  async clear() {
    await storage.removeItem(HISTORY_KEY)
  },
}

export const browserSessionStore: LocalSessionStore = {
  get: async () => (await storage.getItem<WebSession>(SESSION_KEY)) ?? undefined,
  set: (session) => storage.setItem(SESSION_KEY, session).then(() => undefined),
  clear: () => storage.removeItem(SESSION_KEY),
}

export async function getBrowserDeviceId() {
  const current = await storage.getItem<string>(DEVICE_ID_KEY)
  if (current) return current
  const deviceId = createId()
  await storage.setItem(DEVICE_ID_KEY, deviceId)
  return deviceId
}
