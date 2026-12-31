import { useCallback, useEffect, useMemo, useRef, useState } from 'react'

import { browserHistoryStore, browserSessionStore, getBrowserDeviceId } from '../services/browserStore'
import { WebApiError } from '../services/webApi'
import type {
  BrowserHistoryItem,
  LocalHistoryStore,
  LocalSessionStore,
  PairingState,
  SseAdapter,
  SubmitFileInput,
  SubmitTextInput,
  SyncTarget,
  WebApiClient,
  WebDevice,
  WebSession,
} from '../types'
import { useSse } from './useSse'

const emptySession: WebSession = { status: 'unlinked' }
const allDevicesTarget: SyncTarget = { syncAll: true, deviceIds: [] }

export interface UseWebWorkbenchOptions {
  api: WebApiClient
  sse?: SseAdapter
  historyStore?: LocalHistoryStore
  sessionStore?: LocalSessionStore
  initialEntryToken?: string
  initialDeviceName?: string
}

export function useWebWorkbench({
  api,
  sse,
  historyStore = browserHistoryStore,
  sessionStore = browserSessionStore,
  initialEntryToken,
  initialDeviceName,
}: UseWebWorkbenchOptions) {
  const [pairing, setPairing] = useState<PairingState>({ session: emptySession, entryToken: initialEntryToken, entryDeviceName: initialDeviceName })
  const [history, setHistory] = useState<BrowserHistoryItem[]>([])
  const [devices, setDevices] = useState<WebDevice[]>([])
  const [targets, setTargets] = useState<SyncTarget>(allDevicesTarget)
  const [draftText, setDraftText] = useState('')
  const [selectedFile, setSelectedFile] = useState<File>()
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()
  const [feedback, setFeedback] = useState<string>()
  const sessionRef = useRef(pairing.session)
  sessionRef.current = pairing.session
  const { connected: sseConnected, lastEvent } = useSse(
    sse,
    pairing.session.status === 'active',
  )

  useEffect(() => {
    if (!feedback) return
    const timer = window.setTimeout(() => setFeedback(undefined), 2600)
    return () => window.clearTimeout(timer)
  }, [feedback])

  const clearEntryQuery = useCallback(() => {
    const url = new URL(window.location.href)
    url.searchParams.delete('token')
    url.searchParams.delete('entryToken')
    url.searchParams.delete('deviceName')
    window.history.replaceState({}, '', `${url.pathname}${url.search}${url.hash}`)
  }, [])

  const invalidateSession = useCallback(async () => {
    await sessionStore.clear()
    setPairing({ session: emptySession })
    setDevices([])
  }, [sessionStore])

  const isSessionInvalid = (reason: unknown) => reason instanceof WebApiError && (reason.status === 401 || reason.code === 'UNAUTHORIZED' || reason.code === 'SESSION_EXPIRED' || reason.code === 'SESSION_REVOKED')

  const refreshDevices = useCallback(async () => {
    try {
      const nextDevices = await api.listOnlineDevices()
      setDevices(nextDevices)
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      else setError(reason instanceof Error ? reason.message : '在线设备读取失败')
    }
  }, [api, invalidateSession])

  useEffect(() => {
    if (pairing.session.status === 'active') void refreshDevices()
  }, [pairing.session.status, refreshDevices])

  useEffect(() => {
    let mounted = true
    Promise.all([historyStore.list(), sessionStore.get()])
      .then(async ([localHistory, localSession]) => {
        if (!mounted) return
        setHistory(localHistory)
        if (localSession?.token) {
          try {
            const session = await api.getSession()
            if (!mounted) return
            await sessionStore.set({ ...localSession, ...session, token: session.token ?? localSession.token })
            setPairing({ session: { ...localSession, ...session, token: session.token ?? localSession.token } })
          } catch (reason: unknown) {
            if (isSessionInvalid(reason)) await invalidateSession()
            else if (mounted) {
              setPairing({ session: localSession })
            }
          }
        } else if (localSession && mounted) {
          setPairing({ session: localSession })
        }
      })
      .catch((reason: unknown) => {
        if (mounted) setError(reason instanceof Error ? reason.message : '本地历史读取失败')
      })
      .finally(() => {
        if (mounted) setLoading(false)
      })

    return () => {
      mounted = false
    }
  }, [api, historyStore, invalidateSession, refreshDevices, sessionStore])

  // The approval credential can be claimed only once, so persist it before
  // leaving the pairing state and opening authenticated API/SSE connections.
  useEffect(() => {
    const request = pairing.request
    const pollToken = request?.pollToken
    if (pairing.session.status !== 'pairing' || !request || !pollToken) return

    let cancelled = false
    let timer: ReturnType<typeof setTimeout> | undefined
    const poll = async () => {
      try {
        const result = await api.getPairRequest(request.id, pollToken)
        if (cancelled) return
        if (result.session?.token && result.request.status === 'approved') {
          const activeSession = {
            ...result.session,
            deviceId: result.session.deviceId ?? sessionRef.current.deviceId,
            selfDeviceId: result.session.selfDeviceId ?? sessionRef.current.deviceId,
          }
          await sessionStore.set(activeSession)
          if (cancelled) return
          setPairing({ session: activeSession })
          return
        }
        if (result.request.status === 'rejected' || result.request.status === 'expired') {
          setError(result.request.status === 'rejected' ? '桌面端已拒绝此关联申请' : '关联申请已过期，请重新申请')
          setPairing((current) => ({ ...current, session: { ...current.session, status: result.request.status === 'expired' ? 'expired' : 'unlinked' }, request: result.request }))
          return
        }
      } catch (reason: unknown) {
        if (cancelled) return
        if (isSessionInvalid(reason)) {
          setError('关联申请凭据已失效，请重新申请')
          return
        }
        setError(reason instanceof Error ? reason.message : '关联状态读取失败')
      }
      if (!cancelled) timer = setTimeout(poll, 1500)
    }

    void poll()
    return () => {
      cancelled = true
      if (timer) clearTimeout(timer)
    }
  }, [api, pairing.request, pairing.session.status, refreshDevices, sessionStore])

  useEffect(() => {
    if (!lastEvent) return
    if (lastEvent.type === 'session/refresh') {
      if (lastEvent.session.status !== 'unlinked') {
        setPairing((current) => {
          const session = { ...lastEvent.session, token: lastEvent.session.token ?? current.session.token }
          void sessionStore.set(session)
          return { ...current, session }
        })
      }
    }
    if (lastEvent.type === 'device/refresh') setDevices(lastEvent.devices)
    if (lastEvent.type === 'refresh') {
      void refreshDevices()
      if (sessionRef.current.status === 'active') {
        void api.getSession().then(async (session) => {
          const next = { ...session, token: session.token ?? sessionRef.current.token }
          await sessionStore.set(next)
          setPairing((current) => ({ ...current, session: next }))
        }).catch((reason: unknown) => {
          if (isSessionInvalid(reason)) void invalidateSession()
        })
      }
    }
    if (lastEvent.type === 'clipboard/received') {
      const deviceId = sessionRef.current.selfDeviceId ?? sessionRef.current.deviceId
      if (!lastEvent.targetDeviceIds || !deviceId || !lastEvent.targetDeviceIds.includes(deviceId)) return
      setHistory((current) => [lastEvent.item, ...current.filter((item) => item.id !== lastEvent.item.id)])
      void historyStore.put(lastEvent.item)
    }
    if (lastEvent.type === 'sync') {
      const payload = lastEvent.payload
      if (payload && typeof payload === 'object' && 'item' in payload) {
        const targetIds = 'targetDeviceIds' in payload && Array.isArray(payload.targetDeviceIds)
          ? payload.targetDeviceIds.filter((id): id is string => typeof id === 'string')
          : []
        const deviceId = sessionRef.current.selfDeviceId ?? sessionRef.current.deviceId
        if (deviceId && targetIds.includes(deviceId)) {
          const item = payload.item as BrowserHistoryItem
          setHistory((current) => [item, ...current.filter((entry) => entry.id !== item.id)])
          void historyStore.put(item)
        }
      }
    }
    if (lastEvent.type === 'file-transfer/progress') {
      const deviceId = sessionRef.current.selfDeviceId ?? sessionRef.current.deviceId
      if (!lastEvent.payload.targetDeviceIds || !deviceId || !lastEvent.payload.targetDeviceIds.includes(deviceId)) return
      const incoming = lastEvent.payload.item
      if (incoming) {
        setHistory((current) => [incoming, ...current.filter((item) => item.id !== incoming.id)])
        void historyStore.put(incoming)
      } else if (lastEvent.payload.itemId) {
        setHistory((current) => current.map((item) => {
          if (item.id !== lastEvent.payload.itemId || !item.file) return item
          const next = {
            ...item,
            file: {
              ...item.file,
              transferStatus: lastEvent.payload.status ?? item.file.transferStatus,
              progressPercent: lastEvent.payload.progressPercent ?? item.file.progressPercent,
            },
          }
          void historyStore.put(next)
          return next
        }))
      }
    }
    if (lastEvent.type === 'revoked') {
      const revoked = lastEvent.payload
      const sameDevice = typeof revoked === 'object' && revoked !== null && 'deviceId' in revoked && revoked.deviceId
        ? revoked.deviceId === sessionRef.current.deviceId
        : true
      const sameSession = typeof revoked === 'object' && revoked !== null && 'sessionId' in revoked && revoked.sessionId
        ? revoked.sessionId === sessionRef.current.sessionId
        : true
      if (sameDevice && sameSession) void invalidateSession()
    }
  }, [api, historyStore, invalidateSession, lastEvent, refreshDevices, sessionStore])

  const sortedHistory = useMemo(
    () => [...history].sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updatedAt.localeCompare(a.updatedAt)),
    [history],
  )

  const requestPairing = useCallback(async (deviceName: string) => {
    setBusy(true)
    setError(undefined)
    try {
      const deviceId = await getBrowserDeviceId()
      const request = await api.createPairRequest(deviceName, deviceId)
      setPairing((current) => ({ ...current, session: { ...current.session, status: 'pairing' }, request }))
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : '关联申请失败')
    } finally {
      setBusy(false)
    }
  }, [api])

  const activateEntry = useCallback(async (entryToken: string, deviceName: string) => {
    setBusy(true)
    setError(undefined)
    try {
      const deviceId = await getBrowserDeviceId()
      const session = await api.activateEntry(entryToken, deviceName, deviceId)
      const activeSession = { ...session, deviceId: session.deviceId ?? deviceId, selfDeviceId: session.selfDeviceId ?? deviceId }
      await sessionStore.set(activeSession)
      setPairing({ session: activeSession, entryToken: undefined })
      clearEntryQuery()
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      setError(reason instanceof Error ? reason.message : '入口激活失败')
    } finally {
      setBusy(false)
    }
  }, [api, clearEntryQuery, invalidateSession, sessionStore])

  const submitText = useCallback(async () => {
    if (!draftText.trim()) return
    const input: SubmitTextInput = { text: draftText, targets, sourceDeviceId: pairing.session.deviceId }
    setBusy(true)
    setError(undefined)
    setFeedback(undefined)
    try {
      const result = await api.submitText(input)
      await historyStore.put(result.item)
      setHistory((current) => [result.item, ...current.filter((item) => item.id !== result.item.id)])
      if (result.sync.status === 'accepted') setDraftText('')
      setFeedback(result.sync.status === 'accepted' ? '已发送' : result.sync.status === 'partial' ? '部分设备未收到，请查看记录' : '未送达，请检查接收设备')
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      setError(reason instanceof Error ? reason.message : '文本同步失败')
    } finally {
      setBusy(false)
    }
  }, [api, draftText, historyStore, invalidateSession, pairing.session.deviceId, targets])

  const submitFile = useCallback(async () => {
    if (!selectedFile) return
    const input: SubmitFileInput = { file: selectedFile, targets, sourceDeviceId: pairing.session.deviceId }
    setBusy(true)
    setError(undefined)
    setFeedback(undefined)
    try {
      const result = await api.submitFile(input)
      await historyStore.put(result.item)
      setHistory((current) => [result.item, ...current.filter((item) => item.id !== result.item.id)])
      if (result.sync.status === 'accepted') setSelectedFile(undefined)
      setFeedback(result.sync.status === 'accepted' ? '已发送' : result.sync.status === 'partial' ? '部分设备未收到，请查看记录' : '未送达，请检查接收设备')
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      setError(reason instanceof Error ? reason.message : '文件同步失败')
    } finally {
      setBusy(false)
    }
  }, [api, historyStore, invalidateSession, pairing.session.deviceId, selectedFile, targets])

  const removeItem = useCallback(async (id: string) => {
    await historyStore.remove(id)
    setHistory((current) => current.filter((item) => item.id !== id))
  }, [historyStore])

  const clearHistory = useCallback(async () => {
    await historyStore.clear()
    setHistory([])
  }, [historyStore])

  const downloadFile = useCallback(async (item: BrowserHistoryItem) => {
    setBusy(true)
    setError(undefined)
    try {
      const blob = await api.downloadFile(item.id)
      const url = URL.createObjectURL(blob)
      const anchor = document.createElement('a')
      anchor.href = url
      anchor.download = item.file?.name || 'localshare-file'
      anchor.click()
      URL.revokeObjectURL(url)
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      setError(reason instanceof Error ? reason.message : '文件下载失败')
    } finally {
      setBusy(false)
    }
  }, [api, invalidateSession])

  const togglePin = useCallback(async (item: BrowserHistoryItem) => {
    const next = { ...item, pinned: !item.pinned }
    await historyStore.put(next)
    setHistory((current) => current.map((entry) => entry.id === item.id ? next : entry))
  }, [historyStore])

  const activateItem = useCallback(async (item: BrowserHistoryItem) => {
    setBusy(true)
    setError(undefined)
    setFeedback(undefined)
    try {
      if (item.kind === 'file') {
        const blob = await api.downloadFile(item.id)
        const url = URL.createObjectURL(blob)
        const anchor = document.createElement('a')
        anchor.href = url
        anchor.download = item.file?.name || 'localshare-file'
        anchor.click()
        URL.revokeObjectURL(url)
        setFeedback('已开始下载')
      } else {
        const text = item.text ?? item.preview
        try {
          await navigator.clipboard.writeText(text)
        } catch {
          // 局域网 HTTP 不提供 Clipboard API；保持在点击流程中选中文字并复制。
          const textarea = document.createElement('textarea')
          textarea.value = text
          // 只读并固定位置，避免手机弹出键盘、缩放页面或滚动到临时输入框。
          textarea.readOnly = true
          textarea.style.cssText = 'position:fixed;top:0;left:0;opacity:0;font-size:16px;'
          document.body.appendChild(textarea)
          try {
            textarea.focus({ preventScroll: true })
            textarea.select()
            textarea.setSelectionRange(0, text.length)
            if (!document.execCommand('copy')) throw new Error('复制失败，当前浏览器限制了剪贴板访问')
          } finally {
            textarea.remove()
          }
        }
        setFeedback('已复制')
      }
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      setError(reason instanceof Error ? reason.message : '激活失败')
    } finally {
      setBusy(false)
    }
  }, [api, invalidateSession])

  const renewSession = useCallback(async () => {
    try {
      const session = await api.renewSession()
      const next = { ...session, token: session.token ?? sessionRef.current.token }
      await sessionStore.set(next)
      setPairing({ session: next })
      void refreshDevices()
    } catch (reason: unknown) {
      if (isSessionInvalid(reason)) await invalidateSession()
      setError(reason instanceof Error ? reason.message : '会话续期失败')
    }
  }, [api, invalidateSession, refreshDevices, sessionStore])

  return {
    pairing,
    session: pairing.session,
    request: pairing.request,
    history: sortedHistory,
    devices,
    targets,
    draftText,
    selectedFile,
    loading,
    busy,
    error,
    feedback,
    sseConnected,
    setDraftText,
    setSelectedFile,
    setTargets,
    refreshDevices,
    requestPairing,
    activateEntry,
    submitText,
    submitFile,
    removeItem,
    clearHistory,
    downloadFile,
    togglePin,
    activateItem,
    renewSession,
  }
}

export type WebWorkbench = ReturnType<typeof useWebWorkbench>
