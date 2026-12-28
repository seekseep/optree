import { listen } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ArrowLeftIcon, ArrowRightIcon, CheckIcon, ExternalLinkIcon, HighlighterIcon, RotateCwIcon, TriangleAlertIcon, XIcon } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState, type ClipboardEvent } from 'react'
import { toast } from 'sonner'
import { HighlightList } from '@/components/highlights'
import { Markdown } from '@/components/markdown'
import { Button } from '@/components/ui/button'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { api, type Highlight, type Item, type Mark } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { ItemFacts } from './data'

/** webviewは1つだけなので、開く、動かす、閉じるを頼んだ順に行う */
let queue: Promise<unknown> = Promise.resolve()
function inOrder<T>(work: () => Promise<T>) {
  const result = queue.then(work)
  queue = result.catch(() => {})
  return result
}

/** 魚拓を開いているときのURL。Windowsでは http になる */
const CAPTURE_URL = /^(snapshot:\/\/localhost|http:\/\/snapshot\.localhost)\//

/** 元のページと記録を並べ、自分の目で確かめる。ページは別のwebviewを左の枠に重ねて出す */
export function OriginalView({ item }: { item: Item }) {
  const { snapshot, go, reload, send } = useUi()
  const frame = useRef<HTMLDivElement>(null)
  const [url, setUrl] = useState(item.url)
  const [loading, setLoading] = useState(true)
  const [failure, setFailure] = useState<string | null>(null)
  const [tab, setTab] = useState('record')
  const [busy, setBusy] = useState(false)
  const [missing, setMissing] = useState<string[]>([])
  /** ページを開き終えたら見せるハイライト */
  const target = useRef<string | null>(null)
  const highlights = useMemo(() => snapshot.highlights.filter((h) => h.item === item.id), [snapshot, item.id])
  const captures = useMemo(() => snapshot.captures.filter((c) => c.item === item.id), [snapshot, item.id])
  const viewing = CAPTURE_URL.test(url) ? captures.find((c) => c.path === url.replace(CAPTURE_URL, 'snapshots/')) : undefined

  const bounds = useCallback(() => {
    const r = frame.current!.getBoundingClientRect()
    return { x: r.x, y: r.y, width: r.width, height: r.height, viewport: window.innerHeight }
  }, [])

  useEffect(() => {
    let live = true
    let timer: ReturnType<typeof setTimeout>
    inOrder(async () => {
      if (live) await api.browserOpen(item.url, bounds())
    }).catch((e) => { if (live) setFailure(String(e)) })
    const fit = () => void inOrder(async () => {
      if (live) await api.browserFit()
    }).catch(() => {}) // PDFなど、幅を測れないページはそのまま見せる
    const place = () => {
      void inOrder(async () => {
        if (live) await api.browserPlace(bounds())
      })
      clearTimeout(timer)
      timer = setTimeout(fit, 300)
    }
    const observer = new ResizeObserver(place)
    observer.observe(frame.current!)
    window.addEventListener('resize', place)
    const stops = [
      listen<{ url: string; loading: boolean }>('browser-page', ({ payload }) => {
        setUrl(payload.url)
        setLoading(payload.loading)
        if (!payload.loading) fit()
      }),
      listen<string>('browser-download', ({ payload }) => {
        toast('このファイルは普段のブラウザで開きます', { action: { label: '開く', onClick: () => void openUrl(payload) } })
      }),
    ]
    return () => {
      live = false
      clearTimeout(timer)
      observer.disconnect()
      window.removeEventListener('resize', place)
      stops.forEach((s) => void s.then((stop) => stop()))
      void inOrder(api.browserClose)
    }
  }, [item.url, bounds])

  // ページを開いたときと、ハイライトが変わったときに、印を描き直す
  const marks = highlights.map((h) => [h.id, h.kind, h.candidate, h.quote].join()).join('\n')
  useEffect(() => {
    if (loading) return
    let live = true
    const paint = () => inOrder(async () => {
      if (!live) return
      const lost = await api.browserPaint(item.id)
      if (!live) return
      setMissing(lost)
      if (target.current && !lost.includes(target.current)) await api.browserReveal(target.current)
      target.current = null
    }).catch(() => { if (live) setMissing([]) })
    void paint()
    // 後から中身が出てくるページのために、少し待ってもう一度描く
    const timer = setTimeout(() => void paint(), 1500)
    return () => { live = false; clearTimeout(timer) }
  }, [loading, url, marks, item.id])

  const run = async (work: () => Promise<unknown>, done?: string) => {
    setBusy(true)
    try {
      await work()
      if (done) toast.success(done)
      await reload()
      return true
    } catch (e) {
      toast.error(String(e))
      return false
    } finally {
      setBusy(false)
    }
  }
  const mark = async (kind: Mark) => {
    if (await run(() => inOrder(() => api.addHighlight(item.id, kind)))) setTab('marks')
  }
  const reveal = (h: Highlight) => {
    if (missing.includes(h.id)) {
      target.current = h.id
      void run(() => inOrder(() => api.captureOpen(h.capture)))
    } else {
      void run(() => inOrder(() => api.browserReveal(h.id)))
    }
  }
  const askClaude = async () => {
    if (await run(() => inOrder(() => api.captureSave(item.id)))) {
      send(`${item.id} の原本を読んで、気をつけて読みたい箇所に「注意」の候補を付けてください。`)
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
        <div className="bg-muted text-muted-foreground min-w-0 flex-1 truncate rounded-md px-3 py-1.5 text-xs" title={viewing?.url ?? url}>{viewing ? `魚拓(${viewing.date} の写し)` : url}</div>
        {viewing && <Button size="sm" variant="ghost" onClick={() => run(() => inOrder(() => api.browserOpen(viewing.url, bounds())))}>今のページを見る</Button>}
        <Button size="sm" variant="outline" disabled={busy} onClick={() => mark('大事')}><HighlighterIcon style={{ color: 'var(--mark-keep)' }} />大事</Button>
        <Button size="sm" variant="outline" disabled={busy} onClick={() => mark('注意')}><TriangleAlertIcon style={{ color: 'var(--mark-care)' }} />注意</Button>
        <Button size="icon-sm" variant="ghost" aria-label="普段のブラウザで開く" onClick={() => openUrl(viewing?.url ?? url)}><ExternalLinkIcon /></Button>
        <Button size="icon-sm" variant="ghost" aria-label="閉じる" onClick={() => go({ name: 'data', id: item.id })}><XIcon /></Button>
      </div>
      <div className="grid min-h-0 flex-1 grid-cols-[1fr_18rem]">
        <div ref={frame} className="text-muted-foreground min-w-0 p-6">{failure ?? 'ページを開いています'}</div>
        <aside className="overflow-auto border-l px-4 py-4">
          <p className="text-muted-foreground font-mono text-xs">{item.id}</p>
          <h1 className="mt-1 text-base font-semibold">{item.title}</h1>
          <Tabs value={tab} onValueChange={setTab} className="mt-3">
            <TabsList className="w-full"><TabsTrigger value="record">記録</TabsTrigger><TabsTrigger value="marks">ハイライト{highlights.length > 0 && ` ${highlights.length}`}</TabsTrigger></TabsList>
            <TabsContent value="record">
              <div className="mt-2"><ItemFacts item={item} /></div>
              <Markdown text={item.body} className="mt-5" />
              <div className="mt-6 grid gap-3 border-t pt-4">
                {item.checked
                  ? <Button variant="outline" onClick={() => run(() => api.updateItem(item.id, { checked: false }))}>確かめた印を外す</Button>
                  : <Button onClick={() => run(() => api.updateItem(item.id, { checked: true }), '今日の日付で記録しました')}><CheckIcon />自分の目で確かめた</Button>}
                <div tabIndex={0} className="text-muted-foreground focus-visible:ring-ring/50 rounded-md border border-dashed p-3 text-xs leading-5 outline-none focus-visible:ring-2">
                  画像を残すには、画面を撮ってからここを選び、貼り付けます。
                </div>
              </div>
            </TabsContent>
            <TabsContent value="marks" className="pt-2">
              <HighlightList highlights={highlights} captures={captures} missing={missing} busy={busy} onReveal={reveal} onAsk={askClaude}
                onKeep={(h) => run(() => api.updateHighlight(item.id, h.id, { keep: true }))}
                onNote={(h, note) => run(() => api.updateHighlight(item.id, h.id, { note }))}
                onRemove={(h) => run(() => api.removeHighlight(item.id, h.id))}
                onOpen={(c) => run(() => inOrder(() => api.captureOpen(c.path)))}
                onSave={() => run(() => inOrder(() => api.captureSave(item.id)), '魚拓を残しました')} />
            </TabsContent>
          </Tabs>
        </aside>
      </div>
    </div>
  )
}
