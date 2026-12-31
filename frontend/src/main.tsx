import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { StrictMode } from 'react'
import { lazy, Suspense, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'

import type { DesktopAdapter } from './desktop/desktopAdapter'
import type { PairRequest } from './shared/desktop'
import './styles.css'

const ImagePreview = lazy(() => import('./desktop/ImagePreview'))
const CapturePage = lazy(() => import('./desktop/CapturePage'))
const WebPage = lazy(() => import('./web/WebPage'))
const DesktopPage = lazy(async () => {
  const module = await import('./desktop/DesktopPage')
  return { default: module.DesktopPage }
})
const DesktopSettingsPage = lazy(async () => {
  const module = await import('./desktop/DesktopSettingsPage')
  return { default: module.DesktopSettingsPage }
})
const WebServicePage = lazy(async () => {
  const module = await import('./desktop/WebServicePage')
  return { default: module.WebServicePage }
})
const PairRequestDialog = lazy(async () => {
  const module = await import('./desktop/PairRequestDialog')
  return { default: module.PairRequestDialog }
})

declare global {
  interface Window {
    localShareDesktopAdapter?: DesktopAdapter
  }
}

function App() {
  if (window.location.pathname === '/web' || window.location.pathname.startsWith('/web/')) {
    return <Suspense fallback={<div className="app-loading">加载中…</div>}><WebPage /></Suspense>
  }

  const label = isTauri() ? getCurrentWindow().label : 'main'
  if (label === 'preview') return <Suspense fallback={null}><ImagePreview /></Suspense>
  if (label === 'capture') return <Suspense fallback={null}><CapturePage /></Suspense>
  return <DesktopApp />
}

function DesktopApp() {
  const [pathname, setPathname] = useState(() => window.location.pathname)
  const [adapter, setAdapter] = useState<DesktopAdapter | undefined>(() => window.localShareDesktopAdapter)
  const [pairRequest, setPairRequest] = useState<PairRequest>()

  useEffect(() => {
    const preventContextMenu = (event: MouseEvent) => event.preventDefault()
    window.addEventListener('contextmenu', preventContextMenu)
    return () => window.removeEventListener('contextmenu', preventContextMenu)
  }, [])

  useEffect(() => {
    if (adapter) return
    void import('./desktop/desktopAdapter').then(({ createTauriDesktopAdapter }) => setAdapter(createTauriDesktopAdapter()))
  }, [adapter])

  useEffect(() => {
    const onPopState = () => setPathname(window.location.pathname)
    window.addEventListener('popstate', onPopState)
    return () => window.removeEventListener('popstate', onPopState)
  }, [])

  useEffect(() => {
    if (!adapter) return
    return adapter.subscribe((event) => {
      if (event.type === 'pair-request/pending') setPairRequest(event.request)
    })
  }, [adapter])

  const navigate = (nextPathname: string) => {
    window.history.pushState({}, '', nextPathname)
    setPathname(nextPathname)
  }

  if (!adapter) return <div className="app-loading">加载中…</div>
  return <Suspense fallback={<div className="app-loading">加载中…</div>}>
    {pathname.startsWith('/settings')
      ? <DesktopSettingsPage adapter={adapter} onBack={() => navigate('/')} />
      : pathname.startsWith('/web-service')
        ? <WebServicePage adapter={adapter} onBack={() => navigate('/')} />
        : <DesktopPage adapter={adapter} onOpenSettings={() => navigate('/settings')} onOpenWebService={() => navigate('/web-service')} />}
    {pairRequest && <PairRequestDialog adapter={adapter} request={pairRequest} onClose={() => setPairRequest(undefined)} />}
  </Suspense>
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
