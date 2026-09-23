import { useState } from 'react'

import type { PairRequest } from '../shared/desktop'
import type { DesktopAdapter } from './desktopAdapter'

interface PairRequestDialogProps {
  adapter: DesktopAdapter
  request: PairRequest
  onClose: () => void
}

export function PairRequestDialog({ adapter, request, onClose }: PairRequestDialogProps) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()

  const resolve = async (approved: boolean) => {
    setBusy(true)
    setError(undefined)
    try {
      if (approved) await adapter.approvePairRequest(request.id)
      else await adapter.rejectPairRequest(request.id)
      onClose()
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : approved ? '批准关联失败' : '拒绝关联失败')
    } finally {
      setBusy(false)
    }
  }

  return <div className="fixed inset-0 z-50 grid place-items-center bg-black/60 p-4" role="presentation">
    <section className="w-full max-w-[340px] rounded-xl border border-[#2d3036] bg-[#191b1f] p-4 text-[#f1f2f3] shadow-2xl" role="dialog" aria-modal="true" aria-labelledby="pair-request-title">
      <p className="m-0 text-[10px] font-bold tracking-[.13em] text-[#d7f36b]">关联申请</p>
      <h2 className="mb-2 mt-1 text-base" id="pair-request-title">允许 {request.deviceName} 关联？</h2>
      <p className="m-0 text-xs leading-relaxed text-[#959aa4]">该设备将可以查看在线状态并向此电脑发送内容。</p>
      {error && <p className="mb-0 mt-3 text-xs text-[#f27878]" role="alert">{error}</p>}
      <div className="mt-5 flex justify-end gap-2">
        <button className="cursor-pointer rounded-md border border-[#2d3036] bg-transparent px-3 py-2 text-xs text-[#f1f2f3] disabled:cursor-default disabled:opacity-50" type="button" onClick={() => void resolve(false)} disabled={busy}>拒绝</button>
        <button className="cursor-pointer rounded-md border border-[#d7f36b] bg-[#d7f36b] px-3 py-2 text-xs font-medium text-[#101113] disabled:cursor-default disabled:opacity-50" type="button" onClick={() => void resolve(true)} disabled={busy}>允许</button>
      </div>
    </section>
  </div>
}
