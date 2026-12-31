import { convertFileSrc } from '@tauri-apps/api/core'
import type {
  ClipboardItemRecord,
  ConnectivityReport,
  DesktopBootstrapContext,
  DesktopEvent,
  EntryCredential,
  DesktopSettings,
  OnlineDevice,
  PairRequest,
} from '../shared/desktop'

export interface DesktopAdapter {
  getBootstrapContext(): Promise<DesktopBootstrapContext>
  startCapture(): Promise<void>
  previewImage(id?: string): Promise<void>
  saveClipboardFile(id: string): Promise<boolean>
  listClipboardItems(query: string, offset: number, limit: number): Promise<ClipboardItemRecord[]>
  activateClipboardItem(id: string): Promise<void>
  shareClipboardItem(id: string, deviceId: string): Promise<void>
  updateClipboardItemPin(id: string, pinned: boolean): Promise<void>
  deleteClipboardItem(id: string): Promise<void>
  clearClipboardHistory(): Promise<void>
  copyText(text: string): Promise<void>
  subscribe(listener: (event: DesktopEvent) => void): () => void
  getDesktopSettings(): Promise<DesktopSettings>
  updateDesktopSettings(settings: DesktopSettings): Promise<void>
  getConnectivityReport(): Promise<ConnectivityReport>
  rotateSessionToken(): Promise<EntryCredential>
  listLinkedWebDevices(): Promise<OnlineDevice[]>
  removeLinkedWebDevice(id: string): Promise<void>
  listPairRequests(): Promise<PairRequest[]>
  approvePairRequest(id: string): Promise<void>
  rejectPairRequest(id: string): Promise<void>
}

type TauriCore = typeof import('@tauri-apps/api/core')
type TauriEvent = typeof import('@tauri-apps/api/event')
type Unlisten = () => void

let corePromise: Promise<TauriCore> | undefined
let eventPromise: Promise<TauriEvent> | undefined

function loadCore(): Promise<TauriCore> {
  return corePromise ??= import('@tauri-apps/api/core')
}

function loadEvent(): Promise<TauriEvent> {
  return eventPromise ??= import('@tauri-apps/api/event')
}

type RawClipboardItem = {
  id: string
  itemKind: 'text' | 'file'
  content: string
  preview: string
  createdAt: number
  sourceKind: string
  pinned: boolean
  isCurrent: boolean
  fileMeta?: { fileName: string; mimeType: string; sizeBytes: number; transferState: string; localPath?: string; thumbnailDataUrl?: string }
}

function normalizeClipboardItem(item: RawClipboardItem): ClipboardItemRecord {
  const meta = item.fileMeta
  const originalUrl = meta?.mimeType.startsWith('image/') && meta.localPath ? convertFileSrc(meta.localPath) : undefined
  return {
    id: item.id,
    kind: item.itemKind,
    preview: item.preview,
    createdAt: new Date(item.createdAt).toISOString(),
    sourceLabel: item.sourceKind,
    pinned: item.pinned,
    current: item.isCurrent,
    status: item.fileMeta?.transferState as ClipboardItemRecord['status'] || 'active',
    file: item.fileMeta && {
      name: item.fileMeta.fileName,
      mime: item.fileMeta.mimeType,
      size: item.fileMeta.sizeBytes,
      status: item.fileMeta.transferState as ClipboardItemRecord['status'],
      thumbnailUrl: item.fileMeta.thumbnailDataUrl ?? originalUrl,
      originalUrl,
    },
  }
}

type RawLinkedDevice = { id: string; name: string; kind: string; online: boolean; lastIp?: string; lastActiveAt?: number }
function normalizeLinkedDevice(device: RawLinkedDevice): OnlineDevice {
  return { id: device.id, name: device.name, kind: device.kind === 'desktop' ? 'desktop' : 'web', online: device.online, lastIp: device.lastIp, lastActiveAt: device.lastActiveAt ? new Date(device.lastActiveAt).toISOString() : undefined }
}

type RawPairRequest = { id: string; deviceId: string; deviceName: string; status: string; createdAt: number }
function normalizePairRequest(request: RawPairRequest): PairRequest {
  return { id: request.id, deviceName: request.deviceName, deviceKind: 'web', address: '局域网设备', requestedAt: new Date(request.createdAt).toISOString() }
}

const TAURI_EVENTS = [
  ['capture-error', 'capture/error'],
  ['localshare://clipboard/refresh', 'clipboard/refresh'],
  ['localshare://window/shown', 'window/shown'],
  ['localshare://pair-request/pending', 'pair-request/pending'],
  ['localshare://device/revoked', 'device/revoked'],
  ['localshare://runtime/status', 'runtime/status'],
] as const

function mapEvent(
  type: (typeof TAURI_EVENTS)[number][1],
  payload: unknown,
): DesktopEvent {
  if (type === 'capture/error') return { type, message: payload as string }
  if (type === 'clipboard/refresh' || type === 'window/shown') return { type }
  if (type === 'pair-request/pending') return { type, request: normalizePairRequest(payload as RawPairRequest) }
  if (type === 'device/revoked') return { type, deviceId: payload as string }
  const runtime = payload as { status: string; httpPort?: number; httpHost?: string }
  const listening = runtime.status === 'running'
  return { type, status: { listening, address: runtime.httpHost ?? '127.0.0.1', port: runtime.httpPort ?? 0, health: listening ? 'healthy' : 'offline', summary: runtime.status } }
}

export function createTauriDesktopAdapter(): DesktopAdapter {
  return {
    getBootstrapContext: async () => {
      const { invoke } = await loadCore()
      return invoke<DesktopBootstrapContext>('get_bootstrap_context')
    },
    startCapture: async () => { const { invoke } = await loadCore(); await invoke('start_capture') },
    previewImage: async (id) => { const { invoke } = await loadCore(); await invoke('preview_image', { id }) },
    saveClipboardFile: async (id) => { const { invoke } = await loadCore(); return invoke<boolean>('save_clipboard_file', { id }) },
    listClipboardItems: async (search, offset, limit) => { const { invoke } = await loadCore(); const items = await invoke<RawClipboardItem[]>('list_clipboard_items', { search, offset, limit }); return items.map(normalizeClipboardItem) },
    activateClipboardItem: async (id) => { const { invoke } = await loadCore(); await invoke('activate_clipboard_item', { id }) },
    shareClipboardItem: async (id, deviceId) => { const { invoke } = await loadCore(); await invoke('share_clipboard_item', { id, deviceId }) },
    updateClipboardItemPin: async (id, pinned) => { const { invoke } = await loadCore(); await invoke('update_clipboard_item_pin', { id, pinned }) },
    deleteClipboardItem: async (id) => { const { invoke } = await loadCore(); await invoke('delete_clipboard_item', { id }) },
    clearClipboardHistory: async () => { const { invoke } = await loadCore(); await invoke('clear_clipboard_history') },
    copyText: async (text) => { const { invoke } = await loadCore(); await invoke('copy_text', { text }) },
    subscribe: (listener) => {
      let active = true
      const unlisteners: Unlisten[] = []

      void Promise.all(TAURI_EVENTS.map(async ([name, type]) => {
        const { listen } = await loadEvent()
        return listen<unknown>(name, ({ payload }) => listener(mapEvent(type, payload)))
      })).then((nextUnlisteners) => {
        if (!active) {
          nextUnlisteners.forEach((unlisten) => unlisten())
          return
        }
        unlisteners.push(...nextUnlisteners)
      })

      return () => {
        active = false
        unlisteners.splice(0).forEach((unlisten) => unlisten())
      }
    },
    getDesktopSettings: async () => { const { invoke } = await loadCore(); return invoke<DesktopSettings>('get_desktop_settings') },
    updateDesktopSettings: async (settings) => { const { invoke } = await loadCore(); await invoke('update_desktop_settings', { settings }) },
    getConnectivityReport: async () => { const { invoke } = await loadCore(); return invoke<ConnectivityReport>('get_connectivity_report') },
    rotateSessionToken: async () => { const { invoke } = await loadCore(); return invoke<EntryCredential>('rotate_session_token') },
    listLinkedWebDevices: async () => { const { invoke } = await loadCore(); const devices = await invoke<RawLinkedDevice[]>('list_linked_web_devices'); return devices.map(normalizeLinkedDevice) },
    removeLinkedWebDevice: async (id) => { const { invoke } = await loadCore(); await invoke('remove_linked_web_device', { id }) },
    listPairRequests: async () => { const { invoke } = await loadCore(); const requests = await invoke<RawPairRequest[]>('list_pair_requests'); return requests.map(normalizePairRequest) },
    approvePairRequest: async (id) => { const { invoke } = await loadCore(); await invoke('approve_pair_request', { id }) },
    rejectPairRequest: async (id) => { const { invoke } = await loadCore(); await invoke('reject_pair_request', { id }) },
  }
}
