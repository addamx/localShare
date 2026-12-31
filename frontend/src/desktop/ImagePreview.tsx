import { useEffect, useState } from 'react'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export default function ImagePreview() {
  const [image, setImage] = useState<[string, string] | null>(null)
  useEffect(() => {
    const subscription = listen<[string, string] | null>('preview-image', event => setImage(event.payload), { target: 'preview' })
    return () => { void subscription.then(unlisten => unlisten()) }
  }, [])
  if (!image) return null
  const [id, path] = image
  return <img key={id} src={convertFileSrc(path)} alt="" className="block h-screen w-screen object-contain"
    onLoad={({ currentTarget }) => void invoke('show_preview', { id, width: currentTarget.naturalWidth, height: currentTarget.naturalHeight })} />
}
