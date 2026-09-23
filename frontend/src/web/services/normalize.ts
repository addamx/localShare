import type {
  BrowserFileMeta,
  BrowserHistoryItem,
  BrowserHistoryKind,
  PairRequest,
  PairRequestPoll,
  SyncResult,
  SyncStatus,
  TransferStatus,
  WebDevice,
  WebSession,
  WebSessionStatus,
} from '../types'

export type JsonRecord = Record<string, unknown>

export function asRecord(value: unknown): JsonRecord {
  return value && typeof value === 'object' ? value as JsonRecord : {}
}

function stringValue(value: unknown) {
  return typeof value === 'string' ? value : undefined
}

function numberValue(value: unknown) {
  return typeof value === 'number' ? value : undefined
}

function timestamp(value: unknown) {
  if (typeof value === 'number') return new Date(value).toISOString()
  if (typeof value === 'string') return new Date(value).toISOString()
  return new Date().toISOString()
}

function sessionStatus(value: unknown): WebSessionStatus {
  if (value === 'active' || value === 'pairing' || value === 'expired' || value === 'revoked') return value
  return 'unlinked'
}

export function normalizeSession(value: unknown, credential?: string): WebSession {
  const source = asRecord(value)
  const session = asRecord(source.session)
  const item = Object.keys(session).length ? session : source
  const token = stringValue(item.token) ?? stringValue(item.credential) ?? credential
  return {
    status: sessionStatus(item.status ?? item.sessionStatus),
    sessionId: stringValue(item.sessionId) ?? stringValue(item.session_id) ?? stringValue(item.id),
    sessionKind: stringValue(item.sessionKind) ?? stringValue(item.session_kind) ?? stringValue(item.kind),
    deviceId: stringValue(item.deviceId) ?? stringValue(item.selfDeviceId) ?? stringValue(item.self_device_id),
    selfDeviceId: stringValue(item.selfDeviceId) ?? stringValue(item.deviceId),
    deviceName: stringValue(item.deviceName),
    expiresAt: numberValue(item.expiresAt) ?? stringValue(item.expiresAt),
    token,
  }
}

export function normalizeDevice(value: unknown): WebDevice {
  if (typeof value === 'string') return { id: value, name: value, deviceType: 'desktop', online: true }
  const source = asRecord(value)
  const kind = stringValue(source.deviceType) ?? stringValue(source.kind)
  return {
    id: stringValue(source.id) ?? '',
    name: stringValue(source.name) ?? stringValue(source.deviceName) ?? '',
    deviceType: kind === 'web' ? 'web' : 'desktop',
    online: source.online !== false,
    lastIp: stringValue(source.lastIp) ?? stringValue(source.lastKnownIp),
    lastActiveAt: timestamp(source.lastActiveAt ?? source.lastSeenAt),
  }
}

export function normalizeDevices(value: unknown): WebDevice[] {
  const source = asRecord(value)
  const list = Array.isArray(value) ? value : source.devices ?? source.onlineDevices
  return Array.isArray(list) ? list.map(normalizeDevice) : []
}

function transferStatus(value: unknown): TransferStatus {
  if (value === 'receiving' || value === 'received' || value === 'failed') return value
  return 'metadata_only'
}

function syncStatus(value: unknown): SyncStatus {
  if (value === 'syncing' || value === 'accepted' || value === 'partial' || value === 'failed') return value
  return 'accepted'
}

function fileMeta(value: unknown): BrowserFileMeta | undefined {
  const source = asRecord(value)
  if (!Object.keys(source).length) return undefined
  return {
    name: stringValue(source.name) ?? stringValue(source.fileName) ?? '',
    mimeType: stringValue(source.mimeType) ?? 'application/octet-stream',
    size: numberValue(source.size) ?? numberValue(source.sizeBytes) ?? 0,
    transferStatus: transferStatus(source.transferStatus ?? source.transferState),
    progressPercent: numberValue(source.progressPercent),
    downloadUrl: stringValue(source.downloadUrl) ?? stringValue(source.contentUrl),
    thumbnailUrl: stringValue(source.thumbnailUrl) ?? stringValue(source.thumbnailDataUrl),
  }
}

export function normalizeItem(value: unknown): BrowserHistoryItem {
  const source = asRecord(value)
  const file = fileMeta(source.file ?? source.fileMeta)
  const kind: BrowserHistoryKind = source.kind === 'file' || source.itemKind === 'file' || file ? 'file' : 'text'
  const text = stringValue(source.text) ?? stringValue(source.content)
  const preview = stringValue(source.preview) ?? (kind === 'file' ? file?.name ?? '' : text ?? '')
  return {
    id: stringValue(source.id) ?? '',
    kind,
    text: kind === 'text' ? text ?? '' : undefined,
    file: kind === 'file' ? file : undefined,
    preview,
    createdAt: timestamp(source.createdAt ?? source.created_at),
    updatedAt: timestamp(source.updatedAt ?? source.updated_at ?? source.createdAt),
    source: 'web',
    pinned: source.pinned === true,
    syncStatus: syncStatus(source.syncStatus ?? source.sync_status),
  }
}

export function normalizePairRequest(value: unknown): PairRequest {
  const source = asRecord(value)
  const request = asRecord(source.request)
  const item = Object.keys(request).length ? request : source
  return {
    id: stringValue(item.id) ?? '',
    deviceName: stringValue(item.deviceName) ?? stringValue(item.name) ?? '',
    deviceType: 'web',
    createdAt: timestamp(item.createdAt ?? item.created_at),
    status: (item.status as PairRequest['status']) ?? 'pending',
    pollToken: stringValue(source.pollToken) ?? stringValue(item.pollToken),
  }
}

export function normalizePairRequestPoll(value: unknown): PairRequestPoll {
  const source = asRecord(value)
  const request = normalizePairRequest(source.request ? source : value)
  const sessionValue = source.session
  return {
    request,
    session: sessionValue ? normalizeSession(sessionValue) : undefined,
  }
}

export function normalizeSyncResult(value: unknown, fallbackStatus: SyncResult['status'] = 'accepted'): SyncResult {
  const source = asRecord(value)
  const delivered = source.deliveredDevices ?? source.deliveredDeviceIds
  const failed = source.failedDevices ?? source.failedDeviceIds
  const deliveredDeviceIds = Array.isArray(delivered) ? delivered.map((item) => typeof item === 'string' ? item : stringValue(asRecord(item).id) ?? '').filter(Boolean) : []
  const failedDeviceIds = Array.isArray(failed) ? failed.map((item) => typeof item === 'string' ? item : stringValue(asRecord(item).id) ?? '').filter(Boolean) : []
  return {
    status: (source.status as SyncResult['status']) ?? fallbackStatus,
    deliveredDeviceIds,
    failedDeviceIds,
  }
}
