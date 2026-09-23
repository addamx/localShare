import { useEffect, useState } from 'react'
import { QRCodeSVG } from 'qrcode.react'
import type { ConnectivityReport, OnlineDevice, PairRequest } from '../shared/desktop'
import { Button } from '../shared/primitives'
import type { DesktopAdapter } from './desktopAdapter'
import { DesktopTitleBar } from './DesktopTitleBar'
import './desktop.css'

export interface WebServicePageProps {
  adapter: DesktopAdapter
  onBack?: () => void
}

export function WebServicePage({ adapter, onBack }: WebServicePageProps) {
  const [connectivity, setConnectivity] = useState<ConnectivityReport>()
  const [entryUrl, setEntryUrl] = useState<string>()
  const [loading, setLoading] = useState(true)
  const [copyState, setCopyState] = useState<string>()
  const [error, setError] = useState<string>()
  const [devices, setDevices] = useState<OnlineDevice[]>([])
  const [pairRequests, setPairRequests] = useState<PairRequest[]>([])
  const [deviceError, setDeviceError] = useState<string>()
  const [busyAction, setBusyAction] = useState<string>()
  const onlineDevices = devices.filter((device) => device.online)

  const generateEntry = async () => {
    setLoading(true)
    setError(undefined)
    setCopyState(undefined)
    try {
      const report = await adapter.getConnectivityReport()
      setConnectivity(report)
      if (!report.listening) return
      const credential = await adapter.rotateSessionToken()
      setEntryUrl(`http://${report.address}:${report.port}/web/?entryToken=${encodeURIComponent(credential.token)}&deviceName=${encodeURIComponent('我的浏览器')}`)
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Web 入口初始化失败')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void generateEntry()
  }, [adapter])

  useEffect(() => {
    let mounted = true
    Promise.all([adapter.listLinkedWebDevices(), adapter.listPairRequests()])
      .then(([nextDevices, nextPairRequests]) => {
        if (!mounted) return
        setDevices(nextDevices)
        setPairRequests(nextPairRequests)
      })
      .catch((reason: unknown) => {
        if (mounted) setDeviceError(reason instanceof Error ? reason.message : '设备列表读取失败')
      })
    return () => { mounted = false }
  }, [adapter])

  useEffect(() => adapter.subscribe((event) => {
    if (event.type === 'pair-request/pending') {
      setPairRequests((current) => current.some((item) => item.id === event.request.id) ? current : [...current, event.request])
    }
    if (event.type === 'device/revoked') {
      setDevices((current) => current.filter((device) => device.id !== event.deviceId))
    }
  }), [adapter])

  const removeDevice = async (id: string) => {
    setDeviceError(undefined)
    setBusyAction(`remove:${id}`)
    try {
      await adapter.removeLinkedWebDevice(id)
      setDevices((current) => current.filter((device) => device.id !== id))
    } catch (reason: unknown) {
      setDeviceError(reason instanceof Error ? reason.message : '设备移除失败')
    } finally {
      setBusyAction(undefined)
    }
  }

  const resolvePairRequest = async (request: PairRequest, approved: boolean) => {
    setDeviceError(undefined)
    setBusyAction(`pair:${request.id}`)
    try {
      if (approved) await adapter.approvePairRequest(request.id)
      else await adapter.rejectPairRequest(request.id)
      setPairRequests((current) => current.filter(({ id }) => id !== request.id))
      if (approved) setDevices(await adapter.listLinkedWebDevices())
    } catch (reason: unknown) {
      setDeviceError(reason instanceof Error ? reason.message : approved ? '设备关联批准失败' : '设备关联拒绝失败')
    } finally {
      setBusyAction(undefined)
    }
  }

  const copyEntryUrl = async () => {
    if (!entryUrl) return
    setCopyState(undefined)
    try {
      await adapter.copyText(entryUrl)
      setCopyState('链接已复制')
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Web 入口复制失败')
    }
  }

  return (
    <main className="box-border flex h-screen min-h-screen min-w-0 w-full max-w-[560px] flex-col overflow-y-auto bg-[#101113] px-4 pb-5 font-[Inter,ui-sans-serif,system-ui,sans-serif] text-[#f1f2f3] [scrollbar-width:thin] [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-[#d7f36b]">
      <DesktopTitleBar />
      <button className="mb-[18px] cursor-pointer self-start border-0 bg-transparent p-0 text-[11px] text-[#959aa4]" type="button" onClick={onBack}>← 返回设置</button>

      <section className="grid gap-3 rounded-xl border border-[#2d3036] bg-[#191b1f] p-4" aria-labelledby="web-service-title">
        <div>
          <p className="m-0 text-[10px] font-bold tracking-[.13em] text-[#959aa4]">局域网服务</p>
          <h1 className="mb-1 mt-1 text-base font-semibold" id="web-service-title">连接浏览器</h1>
          <p className="m-0 text-[11px] leading-normal text-[#959aa4]">使用同一局域网内的设备扫描二维码，或复制链接后在浏览器打开。</p>
        </div>

        {connectivity && <div className="grid grid-cols-[auto_1fr] gap-x-2.5 gap-y-[5px] rounded-lg bg-[#101113] p-[11px] text-[11px]">
          <span className={`text-[10px] ${connectivity.health === 'healthy' ? 'text-[#d7f36b]' : 'text-[#f27878]'}`}>{connectivity.health === 'healthy' ? '正常' : '离线'}</span>
          <strong>{connectivity.address}:{connectivity.port}</strong>
          <span className="col-start-2 text-[#959aa4]">{connectivity.summary}</span>
        </div>}

        {loading && <p className="m-0 text-[11px] text-[#959aa4]" role="status">正在生成 Web 入口…</p>}
        {entryUrl && <div className="grid justify-items-center gap-3 rounded-lg bg-[#f1f2f3] p-4 text-[#101113]">
          <QRCodeSVG value={entryUrl} size={184} bgColor="#f1f2f3" fgColor="#101113" level="M" includeMargin />
          <p className="m-0 text-center text-[10px] leading-normal text-[#565b65]">二维码与链接仅可关联一个浏览器。</p>
        </div>}

        {entryUrl && <div className="grid gap-2">
          <code className="max-h-20 overflow-y-auto break-all rounded-lg bg-[#101113] p-2.5 text-[10px] leading-normal text-[#c7cbd1]">{entryUrl}</code>
          <div className="flex items-center gap-2">
            <Button className="rounded-[7px] px-[11px] py-2 text-[11px] font-semibold" variant="primary" type="button" onClick={copyEntryUrl}>复制链接</Button>
            <Button className="rounded-[7px] px-[11px] py-2 text-[11px]" variant="secondary" type="button" onClick={generateEntry} disabled={loading}>刷新入口</Button>
            {copyState && <span className="text-[11px] text-[#d7f36b]" role="status">{copyState}</span>}
          </div>
        </div>}

        {!loading && !entryUrl && !error && <p className="m-0 text-[11px] leading-normal text-[#f0c36d]">局域网服务尚未就绪，请稍后刷新。</p>}
        {!loading && !entryUrl && <Button className="w-max rounded-[7px] px-[11px] py-2 text-[11px]" variant="secondary" type="button" onClick={generateEntry}>刷新入口</Button>}
        {error && <p className="m-0 text-[11px] leading-normal text-[#f27878]" role="alert">{error}</p>}
      </section>

      <section className="mt-4 grid gap-[9px] border-t border-[#2d3036] pt-[13px]" aria-labelledby="devices-title">
        <p className="mb-[5px] mt-0 text-[10px] font-bold tracking-[.13em] text-[#959aa4]">待处理关联</p>
        {pairRequests.length === 0 ? <p className="m-0 text-[11px] leading-normal text-[#959aa4]">没有等待处理的设备。</p> : pairRequests.map((request) => (
          <div className="flex min-h-10 items-center gap-[9px]" key={request.id}>
            <span className="h-[7px] w-[7px] rounded-full bg-[#2d3036]" />
            <span className="min-w-0 flex-1"><strong className="block text-xs font-medium">{request.deviceName}</strong><small className="mt-0.5 block overflow-hidden text-ellipsis whitespace-nowrap text-[10px] text-[#959aa4]">{request.address}</small></span>
            <button className="cursor-pointer border-0 bg-transparent text-[10px] text-[#959aa4] hover:text-[#f1f2f3]" type="button" onClick={() => resolvePairRequest(request, false)} disabled={busyAction !== undefined}>拒绝</button>
            <button className="cursor-pointer border-0 bg-transparent text-[10px] text-[#d7f36b] hover:text-[#f1f2f3]" type="button" onClick={() => resolvePairRequest(request, true)} disabled={busyAction !== undefined}>允许</button>
          </div>
        ))}
        <p className="mb-[5px] mt-0 text-[10px] font-bold tracking-[.13em] text-[#959aa4]" id="devices-title">已关联设备</p>
        {onlineDevices.length === 0 ? <p className="m-0 text-[11px] leading-normal text-[#959aa4]">暂无在线的已关联设备。</p> : onlineDevices.map((device) => (
          <div className="flex min-h-10 items-center gap-[9px]" key={device.id}>
            <span className="h-[7px] w-[7px] rounded-full bg-[#d7f36b]" />
            <span className="min-w-0 flex-1"><strong className="block text-xs font-medium">{device.name}</strong><small className="mt-0.5 block overflow-hidden text-ellipsis whitespace-nowrap text-[10px] text-[#959aa4]">{device.lastIp || '地址未知'}</small></span>
            <button className="cursor-pointer border-0 bg-transparent text-[10px] text-[#959aa4] hover:text-[#f1f2f3]" type="button" onClick={() => removeDevice(device.id)} disabled={busyAction !== undefined}>移除</button>
          </div>
        ))}
        {deviceError && <p className="m-0 text-[11px] leading-normal text-[#f27878]" role="alert">{deviceError}</p>}
      </section>
    </main>
  )
}
