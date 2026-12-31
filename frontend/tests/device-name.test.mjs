import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = readFileSync(new URL('../src/web/services/deviceName.ts', import.meta.url), 'utf8')
const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } })
const exports = {}
vm.runInNewContext(outputText, { exports })

for (const [userAgent, prefix] of [
  ['Mozilla/5.0 (Linux; Android 14) Chrome/130.0.0.0 Mobile Safari/537.36', 'android-chrome'],
  ['Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Version/18.0 Mobile/15E148 Safari/604.1', 'ios-safari'],
  ['Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) CriOS/130.0 Mobile/15E148 Safari/604.1', 'ios-chrome'],
  ['Mozilla/5.0 (Windows NT 10.0) Chrome/130.0 Safari/537.36 Edg/130.0', 'windows-edge'],
  ['Mozilla/5.0 (Linux; Android 14) Chrome/130.0 Safari/537.36 EdgA/130.0', 'android-edge'],
  ['Mozilla/5.0 (Macintosh; Intel Mac OS X 14) Firefox/130.0', 'mac-firefox'],
  ['Mozilla/5.0 (Windows NT 10.0) Chrome/130.0 Safari/537.36 OPR/115.0', 'windows-opera'],
]) {
  test(`设备名识别 ${prefix} 并附带四位随机数字`, () => {
    assert.match(exports.createDeviceName(userAgent), new RegExp(`^${prefix}-[1-9][0-9]{3}$`))
  })
}

test('设备名每次生成新随机后缀', () => {
  const math = Object.create(Math)
  const module = {}
  vm.runInNewContext(outputText, { exports: module, Math: math })
  math.random = () => 0
  assert.equal(module.createDeviceName('Android Chrome/130'), 'android-chrome-1000')
  math.random = () => 0.99999
  assert.equal(module.createDeviceName('Android Chrome/130'), 'android-chrome-9999')
})
