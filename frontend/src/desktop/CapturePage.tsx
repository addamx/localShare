import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { PointerEvent } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { ArrowUpRight, Check, Grid3X3, Square, Type, Undo2, X } from 'lucide-react'
import { drawMark, rectangle, within } from './captureDrawing'
import type { Mark, Point, Rect, Tool } from './captureDrawing'
import './capture.css'

const tools = [
  ['box', '矩形', Square], ['arrow', '箭头', ArrowUpRight],
  ['text', '文字', Type], ['mosaic', '马赛克', Grid3X3],
] as const
const colors = [['红色', '#ff4545'], ['黄色', '#ffda3d'], ['蓝色', '#379aff']] as const

export default function CapturePage() {
  const background = useRef<HTMLCanvasElement>(null)
  const result = useRef<HTMLCanvasElement>(null)
  const [screen, setScreen] = useState<ImageBitmap>()
  const [area, setArea] = useState<Rect>()
  const [tool, setTool] = useState<Tool>('box')
  const [color, setColor] = useState<string>(colors[0][1])
  const [marks, setMarks] = useState<Mark[]>([])
  const [drag, setDrag] = useState<{ from: Point; to: Point }>()
  const [typing, setTyping] = useState<Point>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()
  const bounds = { x: 0, y: 0, width: screen?.width ?? 0, height: screen?.height ?? 0 }
  const scale = bounds.width / window.innerWidth
  const selection = area ?? (drag && rectangle(drag.from, drag.to))
  const cancel = () => void invoke('cancel_capture')

  useEffect(() => {
    let disposed = false
    void invoke<ArrayBuffer>('capture_screen').then(bytes => createImageBitmap(new Blob([bytes], { type: 'image/bmp' })))
      .then(bitmap => {
        if (disposed) { bitmap.close(); return }
        setScreen(bitmap)
      }).catch(reason => {
        setError(reason.message)
        void invoke('show_capture')
      })
    return () => { disposed = true }
  }, [])

  useLayoutEffect(() => {
    if (!screen) return
    background.current!.getContext('2d')!.drawImage(screen, 0, 0)
    void invoke('show_capture')
    return () => screen.close()
  }, [screen])

  useLayoutEffect(() => {
    if (!area || !screen) return
    const ctx = result.current!.getContext('2d')!
    ctx.setTransform(1, 0, 0, 1, -area.x, -area.y)
    ctx.drawImage(screen, 0, 0)
    for (const mark of marks) drawMark(ctx, mark, scale)
    if (drag && tool !== 'text') drawMark(ctx, { ...drag, color, tool }, scale)
  }, [area, screen, marks, drag, tool, color, scale])

  function point(event: PointerEvent): Point {
    return within({
      x: Math.round(event.clientX * scale),
      y: Math.round(event.clientY * bounds.height / window.innerHeight),
    }, area ?? bounds)
  }

  function begin(event: PointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || !screen || busy) return
    const from = point(event)
    if (area && tool === 'text') {
      // 已输入文字时让本次点击提交内容。新建输入框时阻止随后 mousedown 抢走焦点。
      if (typing) return
      event.preventDefault()
      setTyping(from)
      return
    }
    event.currentTarget.setPointerCapture(event.pointerId)
    setDrag({ from, to: from })
  }

  function end(event: PointerEvent) {
    if (!drag) return
    const { from } = drag
    const to = point(event)
    setDrag(undefined)
    const rect = rectangle(from, to)
    if (!area) {
      if (rect.width && rect.height) setArea(rect)
    } else if (tool !== 'text' && (rect.width || rect.height)) {
      setMarks(current => [...current, { tool, from, to, color }])
    }
  }

  function undo() {
    if (marks.length) setMarks(current => current.slice(0, -1))
    else setArea(undefined)
  }

  function finish() {
    if (!result.current || busy || drag) return
    setBusy(true)
    setError(undefined)
    result.current.toBlob(blob => {
      void blob!.arrayBuffer().then(bytes => invoke('finish_capture', bytes)).catch(reason => {
        setError(reason.message)
        setBusy(false)
      })
    }, 'image/png')
  }

  useEffect(() => {
    function keydown(event: KeyboardEvent) {
      if (event.isComposing || typing || busy) return
      if (event.key === 'Escape') cancel()
      if (event.key === 'Enter') {
        event.preventDefault()
        finish()
      }
      if (event.ctrlKey && event.key.toLowerCase() === 'z') undo()
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  })

  const left = selection && selection.x / scale
  const top = selection && selection.y / scale
  const bottom = selection && (selection.y + selection.height) / scale
  const toolbarTop = bottom !== undefined && bottom + 56 <= innerHeight ? bottom + 10 : Math.max(8, (top ?? 0) - 52)

  return <main className="capture" onContextMenu={event => event.preventDefault()}>
    <canvas ref={background} width={bounds.width} height={bounds.height} className="capture-background" />
    <div className="capture-surface" onPointerDown={begin} onPointerMove={event => {
      if (drag) setDrag({ from: drag.from, to: point(event) })
    }} onPointerUp={end} onPointerCancel={() => setDrag(undefined)}>
      {selection ? <div className="capture-selection" style={{ left, top, width: selection.width / scale, height: selection.height / scale }}>
        {area && <canvas ref={result} width={area.width} height={area.height} />}
        <span className="capture-size" style={{ top: top! >= 30 ? -28 : 4 }}>{selection.width} × {selection.height}</span>
      </div> : <div className="capture-shade" />}
    </div>
    {typing && <input autoFocus className="capture-text" aria-label="输入标注文字" style={{
      left: typing.x / scale, top: typing.y / scale, color, maxWidth: (area!.x + area!.width - typing.x) / scale,
    }} onKeyDown={event => {
      event.stopPropagation()
      if (event.nativeEvent.isComposing) return
      if (event.key === 'Escape') { event.currentTarget.value = ''; event.currentTarget.blur() }
      if (event.key === 'Enter') event.currentTarget.blur()
    }} onBlur={event => {
      const text = event.target.value
      if (text) setMarks(current => [...current, { tool: 'text', from: typing, color, text }])
      setTyping(undefined)
    }} />}
    {area && !drag && <div className="capture-tools" role="toolbar" aria-label="截图标注" style={{
      top: toolbarTop, left: Math.max(8, Math.min(innerWidth - 350, (area.x + area.width) / scale - 342)),
    }}>
      {tools.map(([name, label, Icon]) => <button key={name} title={label} aria-label={label} aria-pressed={tool === name} onClick={() => setTool(name)}><Icon size={18} /></button>)}
      <i />
      {colors.map(([name, value]) => <button className="swatch" key={name} title={name} aria-label={name} aria-pressed={color === value} onClick={() => setColor(value)}><span style={{ background: value }} /></button>)}
      <i />
      <button title="撤销 (Ctrl+Z)" aria-label="撤销" onClick={undo}><Undo2 size={17} /></button>
      <button title="取消 (Esc)" aria-label="取消" onClick={cancel}><X size={18} /></button>
      <button className="confirm" title="复制到剪贴板 (Enter)" aria-label="完成截图" onClick={finish} disabled={busy}><Check size={19} /></button>
    </div>}
    {(!selection || error) && <div className="capture-hint" role="status">{error ?? '拖动框选截图区域'}　Esc 取消</div>}
  </main>
}
