import { listen } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ArrowLeftIcon, ArrowRightIcon, CheckIcon, ExternalLinkIcon, RotateCwIcon, XIcon } from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type ClipboardEvent } from 'react'
import { toast } from 'sonner'
import { Markdown } from '@/components/markdown'
import { Button } from '@/components/ui/button'
import { api, type Item } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { ItemFacts } from './data'

/** webviewは1つだけなので、開く、動かす、閉じるを頼んだ順に行う */
let queue: Promise<unknown> = Promise.resolve()
function inOrder(work: () => Promise<void>) {
  const result = queue.then(work)
  queue = result.catch(() => {})
  return result
}

/** 元のページと記録を並べ、自分の目で確かめる。ページは別のwebviewを左の枠に重ねて出す */
export function OriginalView({ item }: { item: Item }) {
  const { go, reload } = useUi()
  const frame = useRef<HTMLDivElement>(null)
  const [url, setUrl] = useState(item.url)
  const [loading, setLoading] = useState(true)
  const [failure, setFailure] = useState<string | null>(null)

  const bounds = useCallback(() => {
    const r = frame.current!.getBoundingClientRect()
    return { x: r.x, y: r.y, width: r.width, height: r.height }
  }, [])

  useEffect(() => {
    let live = true
    inOrder(async () => {
      if (live) await api.browserOpen(item.url, bounds())
    }).catch((e) => { if (live) setFailure(String(e)) })
    const place = () => void inOrder(async () => {
      if (live) await api.browserPlace(bounds())
    })
    const observer = new ResizeObserver(place)
    observer.observe(frame.current!)
    window.addEventListener('resize', place)
    const stops = [
      listen<{ url: string; loading: boolean }>('browser-page', ({ payload }) => { setUrl(payload.url); setLoading(payload.loading) }),
      listen<string>('browser-download', ({ payload }) => {
        toast('このファイルは普段のブラウザで開きます', { action: { label: '開く', onClick: () => void openUrl(payload) } })
      }),
    ]
    return () => {
      live = false
      observer.disconnect()
      window.removeEventListener('resize', place)
      stops.forEach((s) => void s.then((stop) => stop()))
      void inOrder(api.browserClose)
    }
  }, [item.url, bounds])

  const run = async (work: () => Promise<unknown>, done?: string) => {
    try {
      await work()
      if (done) toast.success(done)
      await reload()
    } catch (e) {
      toast.error(String(e))
    }
  }

  const paste = (event: ClipboardEvent) => {
    const file = [...event.clipboardData.files].find((f) => f.type.startsWith('image/'))
    if (!file) return
    event.preventDefault()
    void run(async () => api.attachImage(item.id, file.type.split('/')[1], new Uint8Array(await file.arrayBuffer())), '画像を記録に付けました')
  }

  return (
    <div className="flex h-full flex-col" onPaste={paste}>
      <div className="flex items-center gap-1 border-b px-3 py-2">
        <Button size="icon-sm" variant="ghost" aria-label="前のページ" onClick={() => api.browserStep('back')}><ArrowLeftIcon /></Button>
        <Button size="icon-sm" variant="ghost" aria-label="次のページ" onClick={() => api.browserStep('forward')}><ArrowRightIcon /></Button>
        <Button size="icon-sm" variant="ghost" aria-label="読み直す" onClick={() => api.browserStep('reload')}><RotateCwIcon className={loading ? 'animate-spin' : ''} /></Button>
        <div className="bg-muted text-muted-foreground min-w-0 flex-1 truncate rounded-md px-3 py-1.5 text-xs" title={url}>{url}</div>
        <Button size="icon-sm" variant="ghost" aria-label="普段のブラウザで開く" onClick={() => openUrl(url)}><ExternalLinkIcon /></Button>
        <Button size="icon-sm" variant="ghost" aria-label="閉じる" onClick={() => go({ name: 'data', id: item.id })}><XIcon /></Button>
      </div>
      <div className="grid min-h-0 flex-1 grid-cols-[1fr_20rem]">
        <div ref={frame} className="text-muted-foreground min-w-0 p-6">{failure ?? 'ページを開いています'}</div>
        <aside className="overflow-auto border-l px-5 py-4">
          <p className="text-muted-foreground font-mono text-xs">{item.id}</p>
          <h1 className="mt-1 text-base font-semibold">{item.title}</h1>
          <div className="mt-4"><ItemFacts item={item} /></div>
          <Markdown text={item.body} className="mt-5" />
          <div className="mt-6 grid gap-3 border-t pt-4">
            {item.checked
              ? <Button variant="outline" onClick={() => run(() => api.updateItem(item.id, { checked: false }))}>確かめた印を外す</Button>
              : <Button onClick={() => run(() => api.updateItem(item.id, { checked: true }), '今日の日付で記録しました')}><CheckIcon />自分の目で確かめた</Button>}
            <div tabIndex={0} className="text-muted-foreground focus-visible:ring-ring/50 rounded-md border border-dashed p-3 text-xs leading-5 outline-none focus-visible:ring-2">
              画像を残すには、画面を撮ってからここを選び、貼り付けます。
            </div>
          </div>
        </aside>
      </div>
    </div>
  )
}
