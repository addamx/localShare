import { useEffect, useMemo, useRef, useState } from 'react'

import { useWebWorkbench } from './hooks/useWebWorkbench'
import { createSseAdapter } from './services/sse'
import { createWebApi } from './services/webApi'
import type { SseAdapter, WebApiClient } from './types'
import { WebWorkspace } from './components/WebWorkspace'
import { createDeviceName } from './services/deviceName'

export interface WebPageProps {
  api?: WebApiClient
  sse?: SseAdapter
}

export function WebPage({ api, sse }: WebPageProps) {
  const tokenRef = useRef<string | undefined>(undefined)
  const [entry] = useState(() => {
    const params = new URLSearchParams(window.location.search)
    return {
      token: params.get('entryToken') ?? params.get('token') ?? undefined,
      deviceName: params.get('deviceName') ?? createDeviceName(navigator.userAgent),
    }
  })
  const entryTokenRef = useRef(entry.token)
  const defaultAdapters = useMemo(() => ({
    api: createWebApi({ getToken: () => tokenRef.current }),
    sse: createSseAdapter({ getToken: () => tokenRef.current }),
  }), [])
  const workbench = useWebWorkbench({
    api: api ?? defaultAdapters.api,
    sse: sse ?? defaultAdapters.sse,
    initialEntryToken: entry.token,
    initialDeviceName: entry.deviceName,
  })
  tokenRef.current = workbench.session.token
  useEffect(() => {
    const entryToken = entryTokenRef.current
    if (!entryToken || workbench.session.status === 'active') return
    entryTokenRef.current = undefined
    void workbench.activateEntry(entryToken, entry.deviceName)
  }, [entry.deviceName, workbench.activateEntry, workbench.session.status])
  return <WebWorkspace workbench={workbench} />
}

export default WebPage
