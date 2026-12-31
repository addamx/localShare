import { useEffect, useMemo, useRef, useState } from 'react'
import { ArrowRight, ChevronDown, Clipboard, Copy, Download, FileText, Link2, LoaderCircle, Monitor, MoreHorizontal, Paperclip, RefreshCw, Search, Send, Smartphone, Star, Trash2, Upload, X } from 'lucide-react'

import type { WebWorkbench } from '../hooks/useWebWorkbench'
import type { BrowserHistoryItem } from '../types'
import { createDeviceName } from '../services/deviceName'

const inputClass = 'w-full rounded-xl border border-[#dfe3d9] bg-white px-3.5 py-3 text-base outline-none focus:border-[#758d45]'
const primaryButton = 'inline-flex min-h-11 items-center justify-center gap-2 rounded-xl bg-[#d7f36b] px-5 text-sm font-semibold text-[#253015] transition-colors hover:bg-[#cae95a] disabled:cursor-not-allowed disabled:opacity-45'
const iconButton = 'grid h-11 w-11 shrink-0 place-items-center rounded-xl text-[#69715f] transition-colors hover:bg-[#f0f2eb] hover:text-[#252a20] disabled:cursor-not-allowed disabled:opacity-40'

const formatBytes = (size: number) => {
  if (size < 1024) return `${size} B`
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`
  return `${(size / 1024 / 1024).toFixed(1)} MB`
}

const formatDate = (value: string | number) => new Date(value).toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })

function PairingPanel({ workbench }: { workbench: WebWorkbench }) {
  const [deviceName, setDeviceName] = useState(() => workbench.pairing.entryDeviceName ?? createDeviceName(navigator.userAgent))
  const [entryToken, setEntryToken] = useState(workbench.pairing.entryToken ?? '')
  const pending = workbench.session.status === 'pairing'

  return (
    <section className="rounded-3xl border border-[#e2e5dc] bg-white p-6 sm:p-8" aria-labelledby="pairing-heading">
      <div className="mb-5 grid h-12 w-12 place-items-center rounded-2xl bg-[#f0f4e5] text-[#5c732a]"><Monitor size={24} /></div>
      <h1 id="pairing-heading" className="text-2xl font-semibold tracking-tight">{pending ? '在电脑上确认一下' : '连接你的电脑'}</h1>
      <p className="mt-2 text-sm leading-6 text-[#69715f]">{pending ? '请在电脑上的 localShare 中允许连接，页面会自动准备就绪。' : '连接后，就能在这台设备与电脑之间发送文字、图片和文件。'}</p>
      {pending ? (
        <div className="mt-6 flex flex-wrap items-center justify-between gap-3">
          <span className="inline-flex items-center gap-2 text-sm text-[#5c732a]" role="status"><LoaderCircle size={17} className="animate-spin" />等待电脑确认</span>
          <button type="button" className="min-h-11 text-sm text-[#69715f] hover:text-[#252a20]" disabled={workbench.busy} onClick={() => workbench.requestPairing(deviceName)}>重新申请</button>
        </div>
      ) : (
        <>
          <form className="mt-6 flex flex-col gap-3 sm:flex-row sm:items-end" onSubmit={(event) => { event.preventDefault(); void workbench.requestPairing(deviceName) }}>
            <div className="min-w-0 flex-1">
              <label htmlFor="web-device-name" className="mb-2 block text-sm text-[#626958]">这台设备的名称</label>
              <input id="web-device-name" className={inputClass} value={deviceName} onChange={(event) => setDeviceName(event.target.value)} autoComplete="off" />
            </div>
            <button type="submit" className={`${primaryButton} sm:mb-0.5`} disabled={workbench.busy || !deviceName.trim()}>{workbench.busy ? <LoaderCircle size={17} className="animate-spin" /> : <Link2 size={17} />}连接电脑</button>
          </form>
          <details className="mt-5 text-sm text-[#69715f]">
            <summary className="w-fit cursor-pointer py-2 hover:text-[#252a20]">使用连接码</summary>
            <form className="mt-2 flex flex-col gap-3 sm:flex-row" onSubmit={(event) => { event.preventDefault(); void workbench.activateEntry(entryToken, deviceName) }}>
              <label className="sr-only" htmlFor="web-entry-token">连接码</label>
              <input id="web-entry-token" className={inputClass} value={entryToken} onChange={(event) => setEntryToken(event.target.value)} placeholder="粘贴电脑上的连接码" autoComplete="off" />
              <button type="submit" className={`${primaryButton} shrink-0`} disabled={workbench.busy || !entryToken.trim() || !deviceName.trim()}>连接<ArrowRight size={16} /></button>
            </form>
          </details>
        </>
      )}
    </section>
  )
}

function TargetPicker({ workbench }: { workbench: WebWorkbench }) {
  const { targets } = workbench
  const devices = workbench.devices.filter((device) => device.online)
  const selectedNames = devices.filter((device) => targets.deviceIds.includes(device.id)).map((device) => device.name)
  const label = targets.syncAll ? '全部在线设备' : selectedNames.join('、') || '选择接收设备'

  return (
    <details data-menu className="relative min-w-0">
      <summary className="flex min-h-11 cursor-pointer list-none items-center gap-2 text-sm text-[#626958] [&::-webkit-details-marker]:hidden">
        <span className="shrink-0">发送到</span><span className="max-w-[220px] truncate font-medium text-[#252a20]">{label}</span><ChevronDown size={15} className="shrink-0" />
      </summary>
      <div className="absolute right-0 top-full z-20 mt-1 w-[min(300px,calc(100vw-64px))] rounded-2xl border border-[#e2e5dc] bg-white p-3 shadow-xl shadow-[#252a2010]">
        <fieldset disabled={workbench.busy}>
          <legend className="sr-only">接收设备</legend>
          <label className="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg px-2 text-sm hover:bg-[#f5f6f1]">
            <input className="h-4 w-4 accent-[#5c732a]" type="checkbox" checked={targets.syncAll} onChange={(event) => workbench.setTargets({ syncAll: event.target.checked, deviceIds: [] })} />全部在线设备
          </label>
          <div className="my-2 border-t border-[#edf0e8]" />
          {devices.map((device) => (
            <label key={device.id} className="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg px-2 text-sm hover:bg-[#f5f6f1]">
              <input className="h-4 w-4 shrink-0 accent-[#5c732a]" type="checkbox" checked={targets.syncAll ? false : targets.deviceIds.includes(device.id)} onChange={(event) => workbench.setTargets({ syncAll: false, deviceIds: event.target.checked ? [...targets.deviceIds, device.id] : targets.deviceIds.filter((id) => id !== device.id) })} />
              {device.deviceType === 'desktop' ? <Monitor size={17} className="shrink-0" /> : <Smartphone size={17} className="shrink-0" />}
              <span className="min-w-0 flex-1 truncate">{device.name}</span>
            </label>
          ))}
          {!devices.length && <p className="px-2 py-3 text-sm text-[#69715f]">暂时没有可接收的设备</p>}
        </fieldset>
        <button type="button" className="mt-2 flex min-h-11 w-full items-center justify-center gap-2 rounded-lg text-sm text-[#69715f] hover:bg-[#f5f6f1]" disabled={workbench.busy} onClick={workbench.refreshDevices}><RefreshCw size={15} />刷新设备</button>
      </div>
    </details>
  )
}

function ComposePanel({ workbench }: { workbench: WebWorkbench }) {
  const fileInputRef = useRef<HTMLInputElement>(null)
  const [dragging, setDragging] = useState(false)
  const [imageUrl, setImageUrl] = useState<string>()
  const file = workbench.selectedFile
  const hasTarget = workbench.targets.syncAll
    ? workbench.devices.some((device) => device.online)
    : workbench.devices.some((device) => device.online && workbench.targets.deviceIds.includes(device.id))
  const canSend = !workbench.busy && hasTarget && Boolean(file || workbench.draftText.trim())

  useEffect(() => {
    if (!file?.type.startsWith('image/')) {
      setImageUrl(undefined)
      return
    }
    const url = URL.createObjectURL(file)
    setImageUrl(url)
    return () => URL.revokeObjectURL(url)
  }, [file])

  const send = () => file ? workbench.submitFile() : workbench.submitText()

  return (
    <section aria-labelledby="compose-heading">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-x-4">
        <h1 id="compose-heading" className="text-lg font-semibold">发送内容</h1>
        <TargetPicker workbench={workbench} />
      </div>
      <form
        className={`relative rounded-3xl border bg-white transition-[border-color,box-shadow] duration-150 focus-within:border-[#a8b887] focus-within:shadow-[0_0_0_3px_#a8b88715] ${dragging ? 'border-[#758d45] shadow-[0_0_0_4px_#d7f36b55]' : 'border-[#dfe3d9]'}`}
        onSubmit={(event) => { event.preventDefault(); if (canSend) void send() }}
        onKeyDown={(event) => {
          if ((event.ctrlKey || event.metaKey) && event.key === 'Enter' && !event.nativeEvent.isComposing) {
            event.preventDefault()
            if (canSend) void send()
          }
        }}
        onDragOver={(event) => { event.preventDefault(); if (!workbench.busy && event.dataTransfer.types.includes('Files')) setDragging(true) }}
        onDragLeave={(event) => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false) }}
        onDrop={(event) => {
          event.preventDefault()
          setDragging(false)
          if (!workbench.busy && event.dataTransfer.files[0]) workbench.setSelectedFile(event.dataTransfer.files[0])
        }}
      >
        {dragging && <div className="pointer-events-none absolute inset-0 z-10 grid place-content-center justify-items-center gap-3 rounded-3xl bg-[#f2f8e5f5] text-[#52692b]"><Upload size={32} /><span className="text-sm font-medium">松开即可添加文件</span></div>}
        {file ? (
          <div className="flex min-h-[224px] flex-col items-center justify-center gap-3 px-6 py-8">
            {imageUrl ? <img className="max-h-36 max-w-full rounded-xl object-contain" src={imageUrl} alt={file.name} /> : <div className="grid h-16 w-16 place-items-center rounded-2xl bg-[#f0f4e5] text-[#5c732a]"><Paperclip size={28} /></div>}
            <div className="max-w-full text-center"><p className="truncate text-sm font-medium">{file.name}</p><p className="mt-1 text-xs text-[#69715f]">{formatBytes(file.size)}</p></div>
            <button className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3 text-sm text-[#69715f] hover:bg-[#f5f6f1]" type="button" disabled={workbench.busy} onClick={() => workbench.setSelectedFile(undefined)}><X size={15} />移除文件</button>
          </div>
        ) : (
          <textarea
            className="block min-h-[224px] w-full resize-y rounded-t-3xl bg-transparent px-5 py-5 text-base leading-7 outline-none placeholder:text-[#737c68] sm:px-6"
            aria-label="要发送的文字"
            placeholder="写点什么，或直接粘贴图片…"
            value={workbench.draftText}
            disabled={workbench.busy}
            onChange={(event) => workbench.setDraftText(event.target.value)}
            onPaste={(event) => {
              const pastedFile = event.clipboardData.files[0]
              if (pastedFile) { event.preventDefault(); workbench.setSelectedFile(pastedFile) }
            }}
          />
        )}
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[#edf0e8] px-4 py-3 sm:px-5">
          <input ref={fileInputRef} type="file" className="hidden" onChange={(event) => { workbench.setSelectedFile(event.target.files?.[0]); event.target.value = '' }} />
          <button type="button" className="inline-flex min-h-11 items-center gap-2 rounded-xl px-2 text-sm text-[#626958] transition-colors hover:bg-[#f5f6f1] disabled:opacity-40" disabled={workbench.busy} onClick={() => fileInputRef.current?.click()}><Paperclip size={18} />{file ? '更换文件' : '添加文件'}</button>
          <div className="flex items-center gap-4"><span className="hidden text-xs text-[#69715f] sm:inline">Ctrl / ⌘ + Enter</span><button type="submit" className={primaryButton} disabled={!canSend}>{workbench.busy ? <LoaderCircle size={17} className="animate-spin" /> : <Send size={17} />}{workbench.busy ? '处理中' : '发送'}</button></div>
        </div>
      </form>
      {!hasTarget && <p className="mt-3 text-sm text-[#69715f]">{workbench.devices.some((device) => device.online) ? '选择一个接收设备后即可发送。' : '等待接收设备上线，请保持电脑上的 localShare 运行。'}</p>}
    </section>
  )
}

function HistoryRow({ item, workbench }: { item: BrowserHistoryItem; workbench: WebWorkbench }) {
  const menuRef = useRef<HTMLDetailsElement>(null)
  const isFile = item.kind === 'file'
  const unavailable = isFile && workbench.session.status !== 'active'

  return (
    <article className="group flex min-w-0 items-center gap-3 rounded-2xl px-3 py-3 transition-colors hover:bg-[#f5f6f1] sm:px-4">
      <div className="grid h-10 w-10 shrink-0 place-items-center overflow-hidden rounded-xl bg-[#eff2e8] text-[#7a8764]" aria-hidden="true">
        {item.file?.thumbnailUrl ? <img src={item.file.thumbnailUrl} alt="" className="h-full w-full object-cover" loading="lazy" /> : isFile ? <Paperclip size={19} /> : <FileText size={19} />}
      </div>
      <button type="button" className="min-h-11 min-w-0 flex-1 text-left disabled:cursor-not-allowed" aria-label={`${isFile ? '下载' : '复制'}：${isFile ? item.file?.name : item.preview}`} disabled={workbench.busy || unavailable} onClick={() => workbench.activateItem(item)}>
        <span className="line-clamp-2 break-words text-sm leading-6 [overflow-wrap:anywhere]">{isFile ? item.file?.name : item.preview}</span>
        <span className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-[#69715f]">
          {item.pinned && <Star size={11} className="text-[#74853d]" fill="currentColor" aria-label="已置顶" />}
          <span>{formatDate(item.updatedAt)}</span>
          {item.file && <span>{formatBytes(item.file.size)}</span>}
          {item.syncStatus === 'failed' && <span className="text-[#a34537]">未送达</span>}
          {item.syncStatus === 'partial' && <span className="text-[#91681e]">部分设备未收到</span>}
        </span>
      </button>
      <button type="button" className={`${iconButton} sm:w-auto sm:gap-2 sm:px-3 sm:inline-flex`} disabled={workbench.busy || unavailable} aria-label={isFile ? '下载文件' : '复制文字'} title={unavailable ? '连接电脑后下载' : isFile ? '下载文件' : '复制文字'} onClick={() => workbench.activateItem(item)}>{isFile ? <Download size={17} /> : <Copy size={17} />}<span className="hidden text-xs sm:inline">{isFile ? '下载' : '复制'}</span></button>
      <details data-menu ref={menuRef} className="relative">
        <summary className={`${iconButton} list-none [&::-webkit-details-marker]:hidden`} aria-label="更多操作"><MoreHorizontal size={19} /></summary>
        <div className="absolute right-0 top-full z-10 mt-1 w-36 rounded-xl border border-[#e2e5dc] bg-white p-1.5 shadow-lg shadow-[#252a2010]">
          <button type="button" className="flex min-h-11 w-full items-center gap-2 rounded-lg px-3 text-sm hover:bg-[#f5f6f1]" onClick={() => { menuRef.current?.removeAttribute('open'); void workbench.togglePin(item) }}><Star size={15} />{item.pinned ? '取消置顶' : '置顶'}</button>
          <button type="button" className="flex min-h-11 w-full items-center gap-2 rounded-lg px-3 text-sm text-[#a34537] hover:bg-[#fcf1ee]" onClick={() => workbench.removeItem(item.id)}><Trash2 size={15} />删除</button>
        </div>
      </details>
    </article>
  )
}

function HistoryList({ workbench }: { workbench: WebWorkbench }) {
  const [query, setQuery] = useState('')
  const items = useMemo(() => workbench.history.filter((item) => `${item.preview} ${item.file?.name ?? ''}`.toLocaleLowerCase().includes(query.toLocaleLowerCase())), [query, workbench.history])

  return (
    <section aria-labelledby="history-heading">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <h2 id="history-heading" className="text-lg font-semibold">最近记录</h2>
        {workbench.history.length > 0 && <div className="flex items-center gap-2">
          <label className="flex h-11 w-36 items-center gap-2 rounded-xl border border-[#e2e5dc] bg-white px-3 sm:w-48"><Search size={16} className="shrink-0 text-[#69715f]" /><input className="min-w-0 w-full bg-transparent text-base outline-none sm:text-sm" aria-label="搜索历史记录" placeholder="" value={query} onChange={(event) => setQuery(event.target.value)} /></label>
          <details data-menu className="relative">
            <summary className={`${iconButton} list-none [&::-webkit-details-marker]:hidden`} aria-label="历史记录操作"><MoreHorizontal size={19} /></summary>
            <div className="absolute right-0 top-full z-20 mt-1 w-44 rounded-xl border border-[#e2e5dc] bg-white p-1.5 shadow-lg shadow-[#252a2010]"><button type="button" className="flex min-h-11 w-full items-center gap-2 rounded-lg px-3 text-sm text-[#a34537] hover:bg-[#fcf1ee]" onClick={workbench.clearHistory}><Trash2 size={15} />清空本地记录</button></div>
          </details>
        </div>}
      </div>
      <div className="rounded-3xl border border-[#e2e5dc] bg-white p-2">
        {items.length ? items.map((item) => <HistoryRow key={item.id} item={item} workbench={workbench} />) : <div className="grid justify-items-center gap-3 px-5 py-12 text-center"><Clipboard size={27} className="text-[#b0b9a1]" /><p className="text-sm text-[#69715f]">{query ? '没有找到匹配的记录' : '发送和收到的内容，会出现在这里'}</p>{query && <button type="button" className="min-h-11 px-3 text-sm text-[#5c732a] hover:underline" onClick={() => setQuery('')}>清除搜索</button>}</div>}
      </div>
    </section>
  )
}

export function WebWorkspace({ workbench }: { workbench: WebWorkbench }) {
  const active = workbench.session.status === 'active'

  return (
    <div
      className="min-h-dvh bg-[#f7f8f3] px-4 pb-16 text-[#252a20] selection:bg-[#d7f36b80] [&_button]:cursor-pointer [&_summary]:cursor-pointer [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-[#758d45] [&_summary:focus-visible]:outline-2 [&_summary:focus-visible]:outline-offset-2 [&_summary:focus-visible]:outline-[#758d45] [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-offset-2 [&_input:focus-visible]:outline-[#758d45]"
      onPointerDown={(event) => {
        event.currentTarget.querySelectorAll<HTMLDetailsElement>('details[data-menu][open]').forEach((menu) => {
          if (!menu.contains(event.target as Node)) menu.open = false
        })
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.currentTarget.querySelectorAll<HTMLDetailsElement>('details[data-menu][open]').forEach((menu) => {
            if (menu.contains(document.activeElement)) menu.querySelector('summary')?.focus()
            menu.open = false
          })
        }
      }}
    >
      <header className="mx-auto flex max-w-[800px] items-center justify-between gap-4 py-6 sm:py-8">
        <div className="flex items-center gap-2.5"><span className="grid h-9 w-9 place-items-center rounded-xl bg-[#d7f36b] text-[#3f4f23]"><Clipboard size={20} /></span><span className="text-lg font-bold tracking-tight">localShare</span></div>
        {active ? <details data-menu className="relative">
          <summary className="flex min-h-11 cursor-pointer list-none items-center gap-2 text-sm text-[#5c732a] [&::-webkit-details-marker]:hidden"><span className={`h-1.5 w-1.5 rounded-full ${workbench.sseConnected ? 'bg-[#789842]' : 'bg-[#b28a3e]'}`} />{workbench.sseConnected ? '已连接' : '正在重连'}<ChevronDown size={14} /></summary>
          <div className="absolute right-0 top-full z-30 w-52 rounded-2xl border border-[#e2e5dc] bg-white p-3 shadow-xl shadow-[#252a2010]"><p className="truncate px-2 py-2 text-sm text-[#69715f]">{workbench.session.deviceName ?? '当前浏览器'}</p><button type="button" className="flex min-h-11 w-full items-center gap-2 rounded-lg px-2 text-sm hover:bg-[#f5f6f1]" disabled={workbench.busy} onClick={workbench.renewSession}><RefreshCw size={15} />保持连接</button></div>
        </details> : <span className="text-sm text-[#69715f]">{workbench.loading ? '正在连接' : '未连接'}</span>}
      </header>
      {/* Grid 的默认最小列宽会被长文本撑开，显式允许这一列收缩到手机视口。 */}
      <main className="mx-auto grid max-w-[800px] grid-cols-1 gap-8 sm:gap-10">
        {workbench.error && <div role="alert" className="rounded-2xl border border-[#edcfc7] bg-[#fcf1ee] px-4 py-3 text-sm leading-6 text-[#a34537]">{workbench.error}</div>}
        {workbench.loading ? <div className="flex min-h-64 items-center justify-center gap-2 text-sm text-[#69715f]" role="status"><LoaderCircle size={19} className="animate-spin" />正在准备…</div> : <>
          {active ? <ComposePanel workbench={workbench} /> : <PairingPanel workbench={workbench} />}
          <HistoryList workbench={workbench} />
        </>}
      </main>
      {workbench.feedback && <div role="status" className="fixed bottom-6 left-1/2 z-40 max-w-[calc(100vw-32px)] -translate-x-1/2 rounded-2xl bg-[#252a20] px-5 py-3 text-center text-sm text-white shadow-lg">{workbench.feedback}</div>}
    </div>
  )
}
