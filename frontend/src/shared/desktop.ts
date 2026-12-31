export type ClipboardItemKind = 'text' | 'file'

export type ClipboardItemStatus =
  | 'active'
  | 'metadata_only'
  | 'receiving'
  | 'received'
  | 'failed'

export interface ClipboardFileMeta {
  name: string
  mime: string
  size: number
  status: ClipboardItemStatus
  thumbnailUrl?: string
  originalUrl?: string
}

export interface ClipboardItemRecord {
  id: string
  kind: ClipboardItemKind
  preview: string
  createdAt: string
  sourceLabel: string
  pinned: boolean
  current: boolean
  status: ClipboardItemStatus
  file?: ClipboardFileMeta
}

export interface OnlineDevice {
  id: string
  name: string
  kind: 'desktop' | 'web'
  online: boolean
  lastIp?: string
  lastActiveAt?: string
}

export interface PairRequest {
  id: string
  deviceName: string
  deviceKind: 'web' | 'unknown'
  address: string
  requestedAt: string
}

export interface ConnectivityReport {
  listening: boolean
  address: string
  port: number
  health: 'healthy' | 'degraded' | 'offline'
  summary: string
}

export interface DesktopSettings {
  shortcut: string
  captureShortcut: string
  captureShortcutRegistered: boolean
  pinned: boolean
  startHidden: boolean
  autoStart: boolean
}

export interface EntryCredential {
  sessionId: string
  token: string
  expiresAt: number
}

export interface DesktopBootstrapContext {
  runtimeVersion: string
  deviceId: string
  status: string
  httpBaseUrl?: string
}

export type DesktopEvent =
  | { type: 'capture/error'; message: string }
  | { type: 'clipboard/refresh' }
  | { type: 'window/shown' }
  | { type: 'pair-request/pending'; request: PairRequest }
  | { type: 'device/revoked'; deviceId: string }
  | { type: 'runtime/status'; status: ConnectivityReport }
