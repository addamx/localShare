import { useEffect, useState } from 'react'

import type { SseAdapter, WebSseEvent } from '../types'

export function useSse(adapter: SseAdapter | undefined, enabled: boolean) {
  const [lastEvent, setLastEvent] = useState<WebSseEvent>()
  const [connected, setConnected] = useState(false)

  useEffect(() => {
    if (!adapter || !enabled) {
      setConnected(false)
      return
    }

    const disconnect = adapter.connect(
      (event) => {
        setConnected(true)
        setLastEvent(event)
      },
      () => setConnected(false),
    )
    setConnected(true)
    return () => {
      disconnect()
      setConnected(false)
    }
  }, [adapter, enabled])

  return { connected, lastEvent }
}

