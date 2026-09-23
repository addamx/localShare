export type WebSessionStatus = 'unlinked' | 'pairing' | 'active' | 'expired' | 'revoked'

export type BrowserHistoryKind = 'text' | 'file'

export type SyncStatus = 'idle' | 'syncing' | 'accepted' | 'partial' | 'failed'

export type TransferStatus = 'metadata_only' | 'receiving' | 'received' | 'failed'

export interface BrowserHistoryItem {
  id: string
  kind: BrowserHistoryKind
  text?: string
  file?: BrowserFileMeta
  preview: string
  createdAt: string
  updatedAt: string
  source: 'web'
  pinned: boolean
  syncStatus: SyncStatus
}

export interface BrowserFileMeta {
  name: string
  mimeType: string
  size: number
  transferStatus: TransferStatus
  progressPercent?: number
  downloadUrl?: string
  thumbnailUrl?: string
}

export interface WebDevice {
  id: string
  name: string
  deviceType: 'desktop' | 'web'
  online: boolean
  lastIp?: string
  lastActiveAt?: string
}

export interface WebSession {
  status: WebSessionStatus
  sessionId?: string
  sessionKind?: string
  deviceId?: string
  selfDeviceId?: string
  deviceName?: string
  expiresAt?: string | number
  token?: string
}

export interface PairRequest {
  id: string
  deviceName: string
  deviceType: 'web'
  createdAt: string
  status: 'pending' | 'approved' | 'rejected' | 'expired'
  /** One-time capability used only while polling this request. */
  pollToken?: string
}

export interface PairingState {
  session: WebSession
  request?: PairRequest
  entryToken?: string
  entryDeviceName?: string
}

export interface PairRequestPoll {
  request: PairRequest
  session?: WebSession
}

export interface SyncTarget {
  syncAll: boolean
  deviceIds: string[]
}

export interface SyncResult {
  status: Exclude<SyncStatus, 'idle' | 'syncing'>
  deliveredDeviceIds: string[]
  failedDeviceIds: string[]
}

export interface SubmitTextInput {
  text: string
  targets: SyncTarget
  sourceDeviceId?: string
}

export interface SubmitFileInput {
  file: File
  targets: SyncTarget
  sourceDeviceId?: string
}

export interface SubmitResult {
  item: BrowserHistoryItem
  sync: SyncResult
}

export interface ReceiveFileEvent {
  item?: BrowserHistoryItem
  targetDeviceIds?: string[]
  progress?: number
  itemId?: string
  status?: TransferStatus
  progressPercent?: number
  bytesTransferred?: number
  bytesTotal?: number
  errorMessage?: string
}

export interface LegacySyncEvent {
  targetDeviceIds: string[]
  item?: BrowserHistoryItem
  createdAt?: string | number
}

export interface RevokedEvent {
  deviceId?: string
  sessionId?: string
  reason?: string
}

export type WebSseEvent =
  | { type: 'session/refresh'; session: WebSession }
  | { type: 'device/refresh'; devices: WebDevice[] }
  | { type: 'file-transfer/progress'; payload: ReceiveFileEvent }
  | { type: 'clipboard/received'; item: BrowserHistoryItem; targetDeviceIds?: string[] }
  | { type: 'refresh'; payload: unknown }
  | { type: 'sync'; payload: LegacySyncEvent | unknown }
  | { type: 'revoked'; payload: RevokedEvent | unknown }

export interface LocalHistoryStore {
  list(): Promise<BrowserHistoryItem[]>
  put(item: BrowserHistoryItem): Promise<void>
  remove(id: string): Promise<void>
  clear(): Promise<void>
}

export interface LocalSessionStore {
  get(): Promise<WebSession | undefined>
  set(session: WebSession): Promise<void>
  clear(): Promise<void>
}

export interface WebApiClient {
  getSession(): Promise<WebSession>
  activateEntry(entryToken: string, deviceName: string, deviceId?: string): Promise<WebSession>
  createPairRequest(deviceName: string, deviceId?: string): Promise<PairRequest>
  getPairRequest(id: string, pollToken: string): Promise<PairRequestPoll>
  listOnlineDevices(): Promise<WebDevice[]>
  submitText(input: SubmitTextInput): Promise<SubmitResult>
  submitFile(input: SubmitFileInput): Promise<SubmitResult>
  downloadFile(itemId: string): Promise<Blob>
  renewSession(): Promise<WebSession>
}

export interface SseAdapter {
  connect(onEvent: (event: WebSseEvent) => void, onError?: (error: Event) => void): () => void
}
