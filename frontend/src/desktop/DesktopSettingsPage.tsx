import { useEffect, useState } from 'react'
import type { KeyboardEvent } from 'react'
import type { DesktopSettings } from '../shared/desktop'
import type { DesktopAdapter } from './desktopAdapter'
import { useReducedMotion } from './useReducedMotion'
import { DesktopTitleBar } from './DesktopTitleBar'
import './desktop.css'

export interface DesktopSettingsPageProps {
  adapter: DesktopAdapter
  onBack?: () => void
}

export function DesktopSettingsPage({ adapter, onBack }: DesktopSettingsPageProps) {
  const [settings, setSettings] = useState<DesktopSettings>()
  const [saved, setSaved] = useState(false)
  const [error, setError] = useState<string>()
  const [loading, setLoading] = useState(true)
  const [busyAction, setBusyAction] = useState<string>()
  const [recordingShortcut, setRecordingShortcut] = useState<'shortcut' | 'captureShortcut'>()
  const reducedMotion = useReducedMotion()

  const platformShortcutLabel = (shortcut: string) => {
    const isMac = navigator.platform.toLowerCase().includes('mac')
    return shortcut.split('+').map((part) => {
      if (part === 'CommandOrControl' || part === 'Control' || part === 'Ctrl') return isMac && part === 'CommandOrControl' ? '⌘' : 'Ctrl'
      if (part === 'Command' || part === 'Meta' || part === 'Super') return isMac ? '⌘' : 'Win'
      if (part === 'Shift') return isMac ? '⇧' : 'Shift'
      if (part === 'Alt' || part === 'Option') return isMac ? '⌥' : 'Alt'
      return part
    }).join('+')
  }

  const recordShortcut = (event: KeyboardEvent<HTMLInputElement>) => {
    if (!recordingShortcut) return
    event.preventDefault()
    if (event.key === 'Escape') {
      setRecordingShortcut(undefined)
      return
    }
    const modifiers = [
      event.ctrlKey || event.metaKey ? 'CommandOrControl' : undefined,
      event.altKey ? 'Alt' : undefined,
      event.shiftKey ? 'Shift' : undefined,
    ].filter((value): value is string => Boolean(value))
    if (!modifiers.length || ['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return
    const keyNames: Record<string, string> = { ' ': 'Space', ArrowDown: 'ArrowDown', ArrowLeft: 'ArrowLeft', ArrowRight: 'ArrowRight', ArrowUp: 'ArrowUp' }
    const key = event.code?.startsWith('Key')
      ? event.code.slice(3)
      : event.code?.startsWith('Digit')
        ? event.code.slice(5)
        : keyNames[event.key] ?? (event.key.length === 1 ? event.key.toUpperCase() : event.key)
    const shortcut = [...modifiers, key].join('+')
    if (!settings) return
    const next = { ...settings, [recordingShortcut]: shortcut }
    setSaved(false)
    setSettings(next)
    setBusyAction('shortcut')
    setError(undefined)
    void adapter.updateDesktopSettings(next).then(() => {
      setSettings({ ...next, captureShortcutRegistered: recordingShortcut === 'captureShortcut' || settings.captureShortcutRegistered })
      setSaved(true)
    }).catch(reason => {
      setSettings(settings)
      setError(reason.message)
    }).finally(() => setBusyAction(undefined))
    setRecordingShortcut(undefined)
  }

  useEffect(() => {
    let mounted = true
    setLoading(true)
    setError(undefined)
    adapter.getDesktopSettings().then((nextSettings) => {
      if (!mounted) return
      setSettings(nextSettings)
    })
      .catch((reason: unknown) => {
        if (mounted) setError(reason instanceof Error ? reason.message : '设置初始化失败')
      })
      .finally(() => {
        if (mounted) setLoading(false)
      })
    return () => {
      mounted = false
    }
  }, [adapter])


  const saveSettings = async () => {
    if (!settings) return
    setError(undefined)
    setSaved(false)
    setBusyAction('save')
    try {
      await adapter.updateDesktopSettings(settings)
      setSaved(true)
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : '设置保存失败')
    } finally {
      setBusyAction(undefined)
    }
  }

  return (
    <main className={`box-border flex h-screen min-h-screen min-w-0 w-full max-w-[560px] flex-col overflow-y-auto bg-[#101113] px-4 pb-2.5 font-[Inter,ui-sans-serif,system-ui,sans-serif] text-[#f1f2f3] [scrollbar-width:thin] [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-[#d7f36b] [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-offset-2 [&_input:focus-visible]:outline-[#d7f36b]${reducedMotion ? ' motion-reduced' : ''}`}>
      <DesktopTitleBar />
      <button className="mb-[18px] cursor-pointer self-start border-0 bg-transparent p-0 text-[11px] text-[#959aa4]" type="button" onClick={onBack}>← 返回工作台</button>

      <section className="mt-4 grid gap-[9px] border-t border-[#2d3036] pt-[13px]" aria-labelledby="shortcut-title">
        <div>
          <p className="mb-[5px] mt-0 text-[10px] font-bold tracking-[.13em] text-[#959aa4]" id="shortcut-title">快捷键与窗口</p>
          <p className="m-0 text-[11px] leading-normal text-[#959aa4]">点击快捷键后按下新组合，Esc 取消。</p>
        </div>
        {loading && <p className="m-0 text-[11px] leading-normal text-[#959aa4]">正在读取设置…</p>}
        {settings && <>
          {(['shortcut', 'captureShortcut'] as const).map(field => (
            <label key={field} className="flex min-h-[34px] items-center justify-between gap-3 text-[11px] text-[#f1f2f3]">
              <span>{field === 'shortcut' ? '全局显示快捷键' : '截图快捷键'}</span>
              <input className="w-[156px] rounded-[7px] border border-[#2d3036] bg-[#191b1f] px-[9px] py-[7px] font-inherit text-[#f1f2f3]"
                value={recordingShortcut === field ? '按下快捷键组合…' : platformShortcutLabel(settings[field])}
                readOnly disabled={!!busyAction} onFocus={() => setRecordingShortcut(field)} onClick={() => setRecordingShortcut(field)}
                onBlur={() => setRecordingShortcut(undefined)} onKeyDown={recordShortcut} />
            </label>
          ))}
          {!settings.captureShortcutRegistered && <span role="alert" className="text-[11px] text-[#f27878]">截图快捷键注册失败，请更换组合。</span>}
          <label className="flex min-h-[34px] items-center justify-between gap-3 text-[11px] text-[#f1f2f3]">
            <span className="min-w-0"><strong className="block font-medium">窗口置顶</strong><small className="mt-[3px] block overflow-hidden text-ellipsis whitespace-nowrap text-[10px] text-[#959aa4]">工作台始终显示在其他窗口上方</small></span>
            <input className="accent-[#d7f36b]" type="checkbox" checked={settings.pinned} onChange={(event) => setSettings({ ...settings, pinned: event.target.checked })} />
          </label>
          <label className="flex min-h-[34px] items-center justify-between gap-3 text-[11px] text-[#f1f2f3]">
            <span className="min-w-0"><strong className="block font-medium">随系统启动</strong><small className="mt-[3px] block overflow-hidden text-ellipsis whitespace-nowrap text-[10px] text-[#959aa4]">登录系统后自动运行 localShare</small></span>
            <input className="accent-[#d7f36b]" type="checkbox" checked={settings.autoStart} onChange={(event) => { setSettings({ ...settings, autoStart: event.target.checked }); setSaved(false) }} />
          </label>
          <label className="flex min-h-[34px] items-center justify-between gap-3 text-[11px] text-[#f1f2f3]">
            <span className="min-w-0"><strong className="block font-medium">启动时隐藏</strong><small className="mt-[3px] block overflow-hidden text-ellipsis whitespace-nowrap text-[10px] text-[#959aa4]">应用启动后仅保留托盘图标</small></span>
            <input className="accent-[#d7f36b]" type="checkbox" checked={settings.startHidden} onChange={(event) => setSettings({ ...settings, startHidden: event.target.checked })} />
          </label>
        </>}
      </section>

      <footer className="mt-[26px] flex items-center gap-2.5 text-[11px] text-[#d7f36b]">
        <button className="inline-flex min-h-9 w-max items-center justify-center rounded-[7px] border border-[#d7f36b] bg-[#d7f36b] px-3 py-2 text-[11px] font-semibold text-[#101113] hover:bg-[#e3fa91] disabled:cursor-not-allowed disabled:opacity-50" type="button" onClick={saveSettings} disabled={busyAction !== undefined || loading}>保存设置</button>
        {saved && <span role="status">已保存</span>}
        {error && <span role="alert" className="text-[#f27878]">{error}</span>}
      </footer>
    </main>
  )
}
