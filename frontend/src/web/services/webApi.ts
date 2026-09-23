import type {
  SubmitFileInput,
  SubmitResult,
  SubmitTextInput,
  SyncResult,
  WebApiClient,
  WebDevice,
  WebSession,
} from '../types'
import { createId } from './id'
import { asRecord, normalizeDevices, normalizeItem, normalizePairRequest, normalizePairRequestPoll, normalizeSession, normalizeSyncResult } from './normalize'

export class WebApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly code?: string,
  ) {
    super(message)
    this.name = 'WebApiError'
  }
}

interface ApiEnvelope<T> {
  ok?: boolean
  data?: T | null
  error?: {
    code?: string
    message?: string
  } | null
}

export interface WebApiOptions {
  baseUrl?: string
  getToken?: () => string | undefined
  fetcher?: typeof fetch
}

function unwrap<T>(value: T): T {
  const source = asRecord(value)
  return (source.data ?? value) as T
}

function normalizeSubmitResult(value: unknown, fallbackItem: ReturnType<typeof normalizeItem>, targets: SubmitTextInput['targets']): SubmitResult {
  const source = asRecord(unwrap(value))
  const rawItem = source.item ?? source.desktopItem
  const item = rawItem ? normalizeItem(rawItem) : fallbackItem
  const rawSync = source.sync ?? source
  const sync: SyncResult = normalizeSyncResult(rawSync, targets.syncAll || targets.deviceIds.length ? 'accepted' : 'failed')
  return { item: { ...item, syncStatus: sync.status }, sync }
}

function hasSubmitResult(value: unknown) {
  const source = asRecord(unwrap(value))
  return 'sync' in source || 'desktopItem' in source || 'deliveredDevices' in source || 'deliveredDeviceIds' in source
}

export function createWebApi(options: WebApiOptions = {}): WebApiClient {
  const baseUrl = options.baseUrl ?? ''
  const fetcher = options.fetcher ?? fetch

  async function request<T>(path: string, init: RequestInit = {}) {
    const token = options.getToken?.()
    const headers = new Headers(init.headers)
    headers.set('Accept', 'application/json')
    if (token) headers.set('Authorization', `Bearer ${token}`)

    const response = await fetcher(`${baseUrl}${path}`, { ...init, headers })
    const body = (await response.json()) as ApiEnvelope<T>
    if (!response.ok || body.ok === false || body.error) {
      throw new WebApiError(
        body.error?.message ?? `请求失败（${response.status}）`,
        response.status,
        body.error?.code,
      )
    }
    return unwrap(body.data as T)
  }

  return {
    getSession: async () => normalizeSession(await request<unknown>('/api/v1/session')),

    activateEntry: async (entryToken, deviceName, deviceId) => {
      const result = await request<unknown>('/api/v1/session/activate-entry', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ entryToken, deviceId, deviceName }),
      })
      const source = asRecord(result)
      return normalizeSession(source.session ?? result, typeof source.credential === 'string' ? source.credential : undefined)
    },

    createPairRequest: async (deviceName, deviceId) => normalizePairRequest(await request<unknown>('/api/v1/pair-requests', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ deviceId, deviceName, deviceType: 'web' }),
    })),

    getPairRequest: async (id, pollToken) => normalizePairRequestPoll(await request<unknown>(`/api/v1/pair-requests/${encodeURIComponent(id)}`, {
      headers: { 'X-LocalShare-Pair-Token': pollToken },
    })),

    listOnlineDevices: async () => normalizeDevices(await request<unknown>('/api/v1/devices/online')) as WebDevice[],

    submitText: async (input: SubmitTextInput) => {
      const fallbackItem = normalizeItem({ id: createId(), itemKind: 'text', content: input.text, preview: input.text, pinned: false, createdAt: Date.now(), updatedAt: Date.now() })
      const result = await request<unknown>('/api/v1/clipboard-sync', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          content: input.text,
          sourceDeviceId: input.sourceDeviceId ?? '',
          targetDeviceIds: input.targets.deviceIds,
          syncAll: input.targets.syncAll,
          item: { id: fallbackItem.id, kind: 'text', text: input.text },
          targets: input.targets,
        }),
      })
      return normalizeSubmitResult(result, fallbackItem, input.targets)
    },

    submitFile: async (input: SubmitFileInput) => {
      const form = new FormData()
      form.set('file', input.file)
      form.set('targets', JSON.stringify(input.targets))
      const uploaded = await request<unknown>('/api/v1/file-items', { method: 'POST', body: form })
      const uploadedSource = asRecord(unwrap(uploaded))
      const fallbackItem = normalizeItem(uploadedSource.item ?? {
        id: createId(), itemKind: 'file', preview: input.file.name, fileMeta: {
          fileName: input.file.name, mimeType: input.file.type, sizeBytes: input.file.size, transferState: 'received',
        }, createdAt: Date.now(), updatedAt: Date.now(), pinned: false,
      })
      if (hasSubmitResult(uploaded)) return normalizeSubmitResult(uploaded, fallbackItem, input.targets)

      const sync = await request<unknown>('/api/v1/clipboard-sync', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          itemId: fallbackItem.id,
          content: '',
          sourceDeviceId: input.sourceDeviceId ?? '',
          targetDeviceIds: input.targets.deviceIds,
          syncAll: input.targets.syncAll,
          targets: input.targets,
        }),
      })
      return normalizeSubmitResult(sync, fallbackItem, input.targets)
    },

    downloadFile: async (itemId: string) => {
      const token = options.getToken?.()
      const headers = new Headers({ Accept: '*/*' })
      if (token) headers.set('Authorization', `Bearer ${token}`)
      const response = await fetcher(`${baseUrl}/api/v1/file-items/${encodeURIComponent(itemId)}`, { headers })
      if (!response.ok) throw new WebApiError(`文件下载失败（${response.status}）`, response.status)
      return response.blob()
    },

    renewSession: async () => normalizeSession(await request<unknown>('/api/v1/session/renew', { method: 'POST' })),
  }
}
