import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = readFileSync(new URL('../src/web/hooks/useWebWorkbench.ts', import.meta.url), 'utf8')
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS },
})
const item = { id: 'text-1', kind: 'text', text: '完整文字\n第二行 📋', preview: '完整…' }

function createWorkbench({ clipboard, copyResult = true, copyError } = {}) {
  const states = []
  const elements = []
  let selection
  let copied
  const react = {
    useState(value) {
      const index = states.length
      states.push(value)
      return [value, next => { states[index] = next }]
    },
    useCallback: callback => callback,
    useEffect() {},
    useMemo: callback => callback(),
    useRef: value => ({ current: value }),
  }
  // 屏蔽存储和 SSE 副作用，直接验证复制按钮的实际 activateItem 路径。
  const modules = {
    react,
    '../services/browserStore': { browserHistoryStore: {}, browserSessionStore: {} },
    '../services/webApi': { WebApiError: class extends Error {} },
    './useSse': { useSse: () => ({ connected: false }) },
  }
  const exports = {}
  vm.runInNewContext(outputText, {
    exports,
    Error,
    require: id => modules[id],
    navigator: { clipboard },
    document: {
      createElement(tag) {
        assert.equal(tag, 'textarea')
        const element = {
          value: '', style: {}, attached: false, focused: false, readOnly: false,
          focus() { this.focused = true },
          select() { selection = this },
          setSelectionRange(start, end) { this.range = [start, end] },
          remove() { this.attached = false },
        }
        elements.push(element)
        return element
      },
      body: { appendChild(element) { element.attached = true } },
      execCommand(command) {
        assert.equal(command, 'copy')
        assert.ok(selection.attached && selection.focused)
        assert.equal(selection.readOnly, true)
        assert.deepEqual(selection.range, [0, selection.value.length])
        if (copyError) throw copyError
        if (copyResult) copied = selection.value
        return copyResult
      },
    },
  })
  return {
    workbench: exports.useWebWorkbench({ api: {} }),
    elements,
    get copied() { return copied },
    get busy() { return states[7] },
    get error() { return states[8] },
    get feedback() { return states[9] },
  }
}

test('HTTP 手机浏览器缺少 Clipboard API 时复制完整文本', async () => {
  const context = createWorkbench()
  const activation = context.workbench.activateItem(item)
  // HTTP 兼容复制必须在点击的同步调用栈中执行，保留用户手势。
  assert.equal(context.copied, item.text)
  await activation
  assert.equal(context.feedback, '已复制')
  assert.equal(context.error, undefined)
  assert.equal(context.busy, false)
  assert.equal(context.elements[0].attached, false)
})

test('Clipboard API 可用时直接写入，不创建临时元素', async () => {
  let copied
  const context = createWorkbench({ clipboard: { async writeText(text) { copied = text } } })
  await context.workbench.activateItem(item)
  assert.equal(copied, item.text)
  assert.equal(context.feedback, '已复制')
  assert.equal(context.elements.length, 0)
})

test('Clipboard API 拒绝访问时尝试兼容复制', async () => {
  const context = createWorkbench({ clipboard: { async writeText() { throw new Error('NotAllowedError') } } })
  await context.workbench.activateItem(item)
  assert.equal(context.copied, item.text)
  assert.equal(context.feedback, '已复制')
  assert.equal(context.error, undefined)
})

test('文本缺失时保留复制预览内容的行为', async () => {
  const context = createWorkbench()
  await context.workbench.activateItem({ ...item, text: undefined })
  assert.equal(context.copied, item.preview)
})

for (const failure of [{ copyResult: false }, { copyError: new Error('Browser blocked copy') }]) {
  test(`兼容复制${failure.copyError ? '抛错' : '返回失败'}时不提示成功并清理元素`, async () => {
    const context = createWorkbench(failure)
    await context.workbench.activateItem(item)
    assert.equal(context.copied, undefined)
    assert.equal(context.feedback, undefined)
    assert.ok(context.error)
    assert.equal(context.busy, false)
    assert.equal(context.elements[0].attached, false)
  })
}
