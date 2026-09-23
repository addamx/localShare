import type { ReceiveFileEvent, SseAdapter, WebSseEvent } from '../types'
import { asRecord, normalizeDevices, normalizeItem, normalizeSession } from './normalize'

export interface SseOptions {
  url?: string
  getToken?: () => string | undefined
  eventSourceFactory?: (url: string) => EventSource
}

type SseMessage = MessageEvent<string> & { type?: string }

function normalizeEvent(eventType: string, value: unknown): WebSseEvent {
  const payload = asRecord(value)

  // Old Go sends one envelope for every event; Rust may send the payload directly.
  if (eventType === 'sync') {
    const sync = asRecord(payload.sync ?? payload.payload ?? value)
    return {
      type: 'sync',
      payload: {
        targetDeviceIds: Array.isArray(sync.targetDeviceIds) ? sync.targetDeviceIds.filter((id): id is string => typeof id === 'string') : [],
        item: sync.item ? normalizeItem(sync.item) : undefined,
        createdAt: typeof sync.createdAt === 'number' || typeof sync.createdAt === 'string' ? sync.createdAt : undefined,
      },
    }
  }
  if (eventType === 'file-transfer' || eventType === 'file-transfer/progress') {
    const source = asRecord(payload.fileTransfer ?? payload.payload ?? value)
    const event: ReceiveFileEvent = {
      item: source.item ? normalizeItem(source.item) : undefined,
      itemId: typeof source.itemId === 'string' ? source.itemId : undefined,
      targetDeviceIds: Array.isArray(source.targetDeviceIds) ? source.targetDeviceIds.filter((id): id is string => typeof id === 'string') : undefined,
      status: source.status as ReceiveFileEvent['status'],
      progress: typeof source.progress === 'number' ? source.progress : undefined,
      progressPercent: typeof source.progressPercent === 'number' ? source.progressPercent : undefined,
      bytesTransferred: typeof source.bytesTransferred === 'number' ? source.bytesTransferred : undefined,
      bytesTotal: typeof source.bytesTotal === 'number' ? source.bytesTotal : undefined,
      errorMessage: typeof source.errorMessage === 'string' ? source.errorMessage : undefined,
    }
    return { type: 'file-transfer/progress', payload: event }
  }
  if (eventType === 'revoked') {
    const revoked = asRecord(payload.revoked ?? payload.payload ?? value)
    return { type: 'revoked', payload: revoked }
  }
  if (eventType === 'session/refresh') {
    return { type: 'session/refresh', session: normalizeSession(payload.session ?? payload) }
  }
  if (eventType === 'device/refresh') {
    return { type: 'device/refresh', devices: normalizeDevices(payload.devices ?? payload) }
  }
  if (eventType === 'clipboard/received') {
    const item = payload.item ?? payload.payload
    const targetDeviceIds = Array.isArray(payload.targetDeviceIds) ? payload.targetDeviceIds.filter((id): id is string => typeof id === 'string') : undefined
    return { type: 'clipboard/received', item: normalizeItem(item), targetDeviceIds }
  }
  if (eventType === 'message' && typeof payload.type === 'string') {
    return normalizeEvent(payload.type, payload.payload ?? value)
  }
  return { type: 'refresh', payload: value }
}

export function createSseAdapter(options: SseOptions = {}): SseAdapter {
  const url = options.url ?? '/api/v1/events'
  const factory = options.eventSourceFactory ?? ((source) => new EventSource(source))

  return {
    connect(onEvent, onError) {
      const token = options.getToken?.()
      const source = factory(token ? `${url}?token=${encodeURIComponent(token)}` : url)
      const eventNames = ['refresh', 'file-transfer', 'sync', 'revoked', 'session/refresh', 'device/refresh', 'clipboard/received', 'file-transfer/progress'] as const
      const handleEvent = (event: SseMessage) => onEvent(normalizeEvent(event.type ?? 'message', JSON.parse(event.data)))
      const listeners = eventNames.map((name) => {
        const listener = (event: Event) => handleEvent(event as SseMessage)
        source.addEventListener(name, listener)
        return [name, listener] as const
      })
      source.addEventListener('message', handleEvent)
      if (onError) source.addEventListener('error', onError)
      return () => {
        source.removeEventListener('message', handleEvent)
        listeners.forEach(([name, listener]) => source.removeEventListener(name, listener))
        if (onError) source.removeEventListener('error', onError)
        source.close()
      }
    },
  }
}
