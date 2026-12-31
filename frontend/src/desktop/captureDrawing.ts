export type Point = { x: number; y: number }
export type Rect = Point & { width: number; height: number }
export type Tool = 'box' | 'arrow' | 'text' | 'mosaic'
export type Mark = { from: Point; color: string } & (
  | { tool: 'text'; text: string }
  | { tool: Exclude<Tool, 'text'>; to: Point }
)

export function rectangle(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x), y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y),
  }
}

export function within({ x, y }: Point, area: Rect): Point {
  return {
    x: Math.max(area.x, Math.min(x, area.x + area.width)),
    y: Math.max(area.y, Math.min(y, area.y + area.height)),
  }
}

// 所有标注按屏幕物理像素绘制，只在显示时缩放，避免高 DPI 截图导出后变糊。
export function drawMark(ctx: CanvasRenderingContext2D, mark: Mark, scale: number) {
  const { x, y } = mark.from
  ctx.fillStyle = ctx.strokeStyle = mark.color
  ctx.lineWidth = 3 * scale
  ctx.lineJoin = 'round'
  if (mark.tool === 'text') {
    ctx.font = `bold ${18 * scale}px "Microsoft YaHei", sans-serif`
    ctx.textBaseline = 'top'
    ctx.fillText(mark.text, x, y)
    return
  }
  const area = rectangle(mark.from, mark.to)
  if (mark.tool === 'box') {
    ctx.strokeRect(area.x, area.y, area.width, area.height)
  } else if (mark.tool === 'arrow') {
    const dx = mark.to.x - x
    const dy = mark.to.y - y
    const length = Math.hypot(dx, dy)
    const head = Math.min(15 * scale, length * 0.6)
    ctx.save()
    ctx.translate(x, y)
    ctx.rotate(Math.atan2(dy, dx))
    ctx.beginPath()
    ctx.moveTo(0, 0)
    ctx.lineTo(length - head, -1.8 * scale)
    ctx.lineTo(length - head, -head * 0.45)
    ctx.lineTo(length, 0)
    ctx.lineTo(length - head, head * 0.45)
    ctx.lineTo(length - head, 1.8 * scale)
    ctx.fill()
    ctx.restore()
  } else if (area.width && area.height) {
    // 从已合成的选区缩小再按最近邻放大，马赛克也能覆盖之前画的文字和图形。
    const small = document.createElement('canvas')
    small.width = Math.max(1, Math.round(area.width / (14 * scale)))
    small.height = Math.max(1, Math.round(area.height / (14 * scale)))
    const transform = ctx.getTransform()
    small.getContext('2d')!.drawImage(ctx.canvas, area.x + transform.e, area.y + transform.f, area.width, area.height, 0, 0, small.width, small.height)
    ctx.imageSmoothingEnabled = false
    ctx.drawImage(small, area.x, area.y, area.width, area.height)
  }
}
