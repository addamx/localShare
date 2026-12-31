import { getCurrentWindow } from '@tauri-apps/api/window'
import { Scissors, QrCode, Settings, X } from 'lucide-react'

interface DesktopTitleBarProps {
  onCapture?: () => void
  captureHint?: string
  onOpenSettings?: () => void
  onOpenWebService?: () => void
}

export function DesktopTitleBar({ onCapture, captureHint, onOpenSettings, onOpenWebService }: DesktopTitleBarProps) {
  const hideWindow = () => {
    void getCurrentWindow().hide()
  }

  return (
    <header className="-mx-4 mb-2.5 flex h-8 flex-none select-none items-center bg-[#15171a] pl-3 pr-2 text-[#f1f2f3]">
      <div className="flex min-w-0 flex-1 self-stretch items-center" data-tauri-drag-region>
        <span className="text-[11px] font-bold tracking-[-.01em]">LocalShare</span>
      </div>
      <div className="flex items-center gap-0.5">
        {onCapture && <button className="mr-1 flex h-[25px] items-center gap-1 rounded-[5px] px-1.5 text-[11px] text-[#d7f36b] hover:bg-[#d7f36b18]" type="button" onClick={onCapture} title={captureHint}><Scissors size={14} />截图</button>}
        {onOpenWebService && <button className="grid h-[25px] w-[27px] cursor-pointer place-items-center rounded-[5px] border-0 bg-transparent p-0 text-[#959aa4] hover:bg-[#22252a] hover:text-[#f1f2f3] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-[#d7f36b]" type="button" onClick={onOpenWebService} aria-label="打开 Web 服务"><QrCode size={15} /></button>}
        {onOpenSettings && <button className="grid h-[25px] w-[27px] cursor-pointer place-items-center rounded-[5px] border-0 bg-transparent p-0 text-[#959aa4] hover:bg-[#22252a] hover:text-[#f1f2f3] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-[#d7f36b]" type="button" onClick={onOpenSettings} aria-label="打开设置"><Settings size={15} /></button>}
        <button className="grid h-[25px] w-[27px] cursor-pointer place-items-center rounded-[5px] border-0 bg-transparent p-0 text-[#959aa4] hover:bg-[#22252a] hover:text-[#f1f2f3] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-[#d7f36b]" type="button" onClick={hideWindow} aria-label="隐藏窗口"><X size={15} /></button>
      </div>
    </header>
  )
}
