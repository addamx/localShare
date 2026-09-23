import { useEffect, useRef, useState } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalPosition } from '@tauri-apps/api/dpi'
import { Menu } from '@tauri-apps/api/menu'
import { File, Search, Sparkles, Star, X } from 'lucide-react'
import type { ClipboardItemRecord, OnlineDevice } from '../shared/desktop'
import { Button, EmptyState } from '../shared/primitives'
import type { DesktopAdapter } from './desktopAdapter'
import { useReducedMotion } from './useReducedMotion'
import { DesktopTitleBar } from './DesktopTitleBar'
// Keep the small CSS surface for browser-specific scrollbar behavior.
import './desktop.css'

export interface DesktopPageProps {
  adapter: DesktopAdapter
  onOpenSettings?: () => void
  onOpenWebService?: () => void
}

function formatTime(value: string): string {
  return new Intl.DateTimeFormat('zh-CN', {
    hour: '2-digit',
    minute: '2-digit',
  }).format(new Date(value))
}

function ItemGlyph({ item }: { item: ClipboardItemRecord }) {
  return <span className="grid h-6 w-6 shrink-0 place-items-center rounded-md bg-[#d7f36b16] text-[#d7f36b]" aria-hidden="true">{item.kind === 'file' ? <File size={14} /> : <Sparkles size={14} />}</span>
}

export function DesktopPage({ adapter, onOpenSettings, onOpenWebService }: DesktopPageProps) {
  const [items, setItems] = useState<ClipboardItemRecord[]>([])
  const [query, setQuery] = useState('')
  const [selectedId, setSelectedId] = useState<string>()
  const [busyId, setBusyId] = useState<string>()
  const [error, setError] = useState<string>()
  const [notice, setNotice] = useState<string>()
  const reducedMotion = useReducedMotion()
  const searchRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLElement>(null)

  useEffect(() => {
    if (!notice) return
    const timer = window.setTimeout(() => setNotice(undefined), 2400)
    return () => window.clearTimeout(timer)
  }, [notice])

  const refresh = () => {
    adapter.listClipboardItems(query).then(setItems).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '剪贴板历史读取失败'))
  }

  useEffect(() => {
    refresh()
    return adapter.subscribe((event) => {
      if (event.type === 'clipboard/refresh') refresh()
      if (event.type === 'window/shown') {
        setSelectedId(undefined)
        listRef.current?.scrollTo({ top: 0, behavior: 'instant' })
      }
    })
  }, [adapter, query])

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // 保留输入法选词和带修饰键的编辑操作，普通上下键用于选择列表。
      if (event.isComposing) return
      if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && items.length) {
        event.preventDefault()
        const currentIndex = items.findIndex((item) => item.id === selectedId)
        const nextIndex = currentIndex === -1
          ? event.key === 'ArrowDown' ? 0 : items.length - 1
          : Math.max(0, Math.min(items.length - 1, currentIndex + (event.key === 'ArrowDown' ? 1 : -1)))
        setSelectedId(items[nextIndex].id)
        // 聚焦条目以复用 Enter/Delete 操作，并让选中项保持可见。
        const row = listRef.current?.querySelectorAll<HTMLElement>('[data-clipboard-item]')[nextIndex]
        row?.focus({ preventScroll: true })
        row?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        searchRef.current?.focus()
      }
      if (event.key === 'Escape') {
        event.preventDefault()
        if (query) {
          setQuery('')
          searchRef.current?.focus()
        }
        void getCurrentWindow().hide()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [items, query, selectedId])

  const activate = (item: ClipboardItemRecord) => {
    const showProcessing = item.kind === 'file' && item.status !== 'received'
    if (showProcessing) setBusyId(item.id)
    adapter.activateClipboardItem(item.id).then(() => {
      setSelectedId(item.id)
      refresh()
    }).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '激活失败')).finally(() => {
      if (showProcessing) setBusyId(undefined)
    })
  }

  const togglePin = (item: ClipboardItemRecord) => {
    adapter.updateClipboardItemPin(item.id, !item.pinned).then(refresh).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '收藏失败'))
  }

  const remove = (item: ClipboardItemRecord) => {
    adapter.deleteClipboardItem(item.id).then(() => {
      setSelectedId((current) => current === item.id ? undefined : current)
      refresh()
    }).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '删除失败'))
  }

  const clearHistory = () => {
    adapter.clearClipboardHistory().then(() => {
      setItems([])
      setSelectedId(undefined)
    }).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '清空历史失败'))
  }

  const share = (item: ClipboardItemRecord, device: OnlineDevice) => {
    setError(undefined)
    setNotice(undefined)
    setBusyId(item.id)
    adapter.shareClipboardItem(item.id, device.id).then(() => {
      setNotice(`已推送至 ${device.name}`)
    }).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '共享失败')).finally(() => setBusyId(undefined))
  }

  const openItemMenu = async (item: ClipboardItemRecord, x: number, y: number) => {
    const devices = (await adapter.listLinkedWebDevices()).filter((device) => device.online)
    const menu = await Menu.new({ items: [
      { text: item.pinned ? '取消收藏' : '收藏', action: () => togglePin(item) },
      { text: '删除', action: () => remove(item) },
      { text: '共享', items: devices.length ? devices.map((device) => ({
        text: device.name,
        enabled: !busyId,
        action: () => share(item, device),
      })) : [{ text: '暂无在线设备', enabled: false }] },
    ] })
    try {
      await menu.popup(new LogicalPosition(x, y))
    } finally {
      await menu.close()
    }
  }

  return (
    <main className={`box-border flex h-screen min-h-screen min-w-0 w-full max-w-[560px] flex-col overflow-hidden bg-[#101113] px-4 pb-2.5 font-[Inter,ui-sans-serif,system-ui,sans-serif] text-[#f1f2f3] [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-[#d7f36b] [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-offset-2 [&_input:focus-visible]:outline-[#d7f36b]${reducedMotion ? ' motion-reduced' : ''}`}>
      <DesktopTitleBar onOpenSettings={onOpenSettings} onOpenWebService={onOpenWebService} />

      <section className="mb-2.5 flex h-9 flex-none items-center gap-2 rounded-lg border border-[#2d3036] bg-[#191b1f] px-2.5 text-xs text-[#959aa4]" aria-label="搜索剪贴板历史">
        <Search size={15} aria-hidden="true" />
        <input
          ref={searchRef}
          value={query}
          onChange={(event) => { setQuery(event.target.value); setSelectedId(undefined) }}
          placeholder=""
          aria-label="搜索历史记录"
          className="min-w-0 flex-1 border-0 bg-transparent font-inherit text-[#f1f2f3] outline-none placeholder:text-[#959aa4]"
        />
        <kbd className="rounded border border-[#2d3036] px-1.5 py-0.5 text-[10px] text-[#959aa4]">⌘ K</kbd>
      </section>

      <section ref={listRef} className="desktop-list grid min-h-0 min-w-0 flex-1 content-start gap-[5px] overflow-x-hidden overflow-y-auto" aria-label="剪贴板历史">
        {error && <div className="max-w-full [overflow-wrap:anywhere] rounded-lg border border-[#f2787844] bg-[#f2787812] px-2.5 py-[9px] text-[11px] text-[#f5a0a0]" role="alert">{error}</div>}
        {items.length === 0 ? (
          <EmptyState
            className="grid justify-items-center gap-[5px] rounded-[9px] border border-dashed border-[#2d3036] px-4 py-9 text-center text-[10px] text-[#959aa4] [&_strong]:text-[13px] [&_strong]:text-[#f1f2f3]"
            icon={<span className="text-2xl text-[#d7f36b]"><Sparkles size={24} /></span>}
            title="还没有剪贴板记录"
            description="复制文本或文件后，会在这里出现。"
          />
        ) : items.map((item) => (
          <article
            className={`group relative flex w-full min-w-0 cursor-pointer items-start gap-2 rounded-lg border bg-[#191b1f] p-2 outline-none transition-[background,border-color,transform] duration-150 hover:border-[#2d3036] hover:bg-[#22252a] focus-visible:border-[#2d3036] focus-visible:bg-[#22252a] active:scale-[.995]${selectedId === item.id ? ' border-[#2d3036] bg-[#22252a]' : ' border-transparent'}`}
            key={item.id}
            data-clipboard-item
            tabIndex={0}
            onFocus={() => setSelectedId(item.id)}
            onKeyDown={(event) => {
              if (event.currentTarget !== event.target) return
              if (event.key === 'Enter') activate(item)
              if (event.key === 'Delete') remove(item)
            }}
            onClick={() => activate(item)}
            onContextMenu={(event) => {
              event.preventDefault()
              setSelectedId(item.id)
              void openItemMenu(item, event.clientX, event.clientY).catch((reason: unknown) => setError(reason instanceof Error ? reason.message : '菜单打开失败'))
            }}
          >
            <ItemGlyph item={item} />
            <div className="min-w-0 flex-1 text-left">
              {item.file?.thumbnailUrl && <img src={item.file.thumbnailUrl} alt={item.file.name} loading="lazy" decoding="async" className="mb-1.5 h-16 max-w-full rounded-md object-contain object-left" />}
              {(!item.file?.thumbnailUrl || item.preview !== '图片') && <span className="block overflow-hidden text-ellipsis whitespace-nowrap text-xs leading-[1.3]">{item.preview}</span>}
              <span className="mt-1 block overflow-hidden text-ellipsis whitespace-nowrap text-[10px] text-[#959aa4]">
                {item.sourceLabel} · {formatTime(item.createdAt)}
                {item.file ? ` · ${item.file.name}` : ''}
              </span>
            </div>
            <div className="flex gap-0.5">
              <button className="h-[23px] w-[23px] rounded-[5px] border-0 bg-transparent text-[#959aa4] hover:bg-[#22252a] hover:text-[#f1f2f3] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#d7f36b]" type="button" onClick={(event) => { event.stopPropagation(); togglePin(item) }} aria-label={item.pinned ? '取消收藏' : '收藏'}>
                {item.pinned ? <Star size={14} fill="currentColor" /> : <Star size={14} />}
              </button>
              <button className="h-[23px] w-[23px] rounded-[5px] border-0 bg-transparent text-[#959aa4] hover:bg-[#22252a] hover:text-[#f1f2f3] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#d7f36b]" type="button" onClick={(event) => { event.stopPropagation(); remove(item) }} aria-label="删除记录"><X size={14} /></button>
            </div>
            {busyId === item.id && <span className="absolute bottom-[9px] right-3 text-[9px] text-[#d7f36b]" role="status">处理中</span>}
          </article>
        ))}
      </section>
      {notice && <div className="pointer-events-none fixed bottom-4 left-1/2 z-50 max-w-[calc(100vw-32px)] -translate-x-1/2 rounded-lg border border-[#2d3036] bg-[#22252a] px-3 py-2 text-xs shadow-lg" role="status">{notice}</div>}

    </main>
  )
}
