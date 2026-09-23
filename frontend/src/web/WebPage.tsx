import { useEffect, useMemo, useRef } from 'react'

import { useWebWorkbench } from './hooks/useWebWorkbench'
import { createSseAdapter } from './services/sse'
import { createWebApi } from './services/webApi'
import type { SseAdapter, WebApiClient } from './types'
import { WebWorkspace } from './components/WebWorkspace'

export interface WebPageProps {
  api?: WebApiClient
  sse?: SseAdapter
}

export function WebPage({ api, sse }: WebPageProps) {
  const tokenRef = useRef<string | undefined>(undefined)
  const entryTokenRef = useRef<string | undefined>(undefined)
  const entryDeviceNameRef = useRef('我的浏览器')
  if (entryTokenRef.current === undefined) {
    const params = new URLSearchParams(window.location.search)
    entryTokenRef.current = params.get('entryToken') ?? params.get('token') ?? undefined
    entryDeviceNameRef.current = params.get('deviceName') ?? '我的浏览器'
  }
  const defaultAdapters = useMemo(() => ({
    api: createWebApi({ getToken: () => tokenRef.current }),
    sse: createSseAdapter({ getToken: () => tokenRef.current }),
  }), [])
  const workbench = useWebWorkbench({
    api: api ?? defaultAdapters.api,
    sse: sse ?? defaultAdapters.sse,
    initialEntryToken: entryTokenRef.current,
    initialDeviceName: entryDeviceNameRef.current,
  })
  tokenRef.current = workbench.session.token
  useEffect(() => {
    const entryToken = entryTokenRef.current
    if (!entryToken || workbench.session.status === 'active') return
    entryTokenRef.current = undefined
    void workbench.activateEntry(entryToken, entryDeviceNameRef.current)
  }, [workbench.activateEntry, workbench.session.status])
  return <WebWorkspace workbench={workbench} />
}

export default WebPage
