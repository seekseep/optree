import { listen } from '@tauri-apps/api/event'
import { DatabaseIcon, LibraryIcon, SettingsIcon, TreesIcon } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'
import { ChatPanel } from '@/components/chat-panel'
import { Logo } from '@/components/logo'
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { api, type Snapshot } from '@/lib/api'
import { Chat } from '@/lib/chat'
import { tauriTransport } from '@/lib/transport'
import { UiContext, type Ui, type View } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { DataView } from '@/views/data'
import { Home } from '@/views/home'
import { OriginalView } from '@/views/original'
import { SettingsView } from '@/views/settings'
import { SourcesView } from '@/views/sources'
import { TopicView } from '@/views/topic'
import { Welcome } from '@/views/welcome'

const chat = new Chat(tauriTransport)

/** チャットのClaudeから届いた「この画面を開いて」を、画面の移動に直す */
function commandToView(command: { view: string; id: string }): View | null {
  switch (command.view) {
    case 'home': return { name: 'home' }
    case 'sources': return { name: 'sources' }
    case 'data': return { name: 'data', id: command.id || undefined }
    case 'topic': return { name: 'topic', id: command.id }
    case 'opinion': return { name: 'topic', id: command.id, tab: 'opinion' }
    case 'original': return { name: 'original', id: command.id }
    default: return null
  }
}

const NAV = [
  { view: { name: 'home' } as View, label: '意見の木', icon: TreesIcon },
  { view: { name: 'data' } as View, label: 'データ', icon: DatabaseIcon },
  { view: { name: 'sources' } as View, label: '情報源', icon: LibraryIcon },
]

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null)
  const [ready, setReady] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [view, setView] = useState<View>({ name: 'home' })
  const [draft, setDraft] = useState('')

  const reload = useCallback(async () => {
    try {
      setSnapshot(await api.refresh())
    } catch (e) {
      toast.error(String(e))
    }
  }, [])
  const open = useCallback(async (run: () => Promise<Snapshot | null>) => {
    try {
      const next = await run()
      await chat.reset()
      setSnapshot(next)
      setView({ name: 'home' })
      setError(null)
    } catch (e) {
      setError(String(e))
      toast.error(String(e))
    } finally {
      setReady(true)
    }
  }, [])

  useEffect(() => { void open(api.openLast) }, [open])
  useEffect(() => {
    const stops = [
      listen('data-changed', () => void reload()),
      listen<{ view: string; id: string }>('ui-command', ({ payload }) => {
        const next = commandToView(payload)
        if (next) setView(next)
      }),
    ]
    return () => stops.forEach((s) => void s.then((stop) => stop()))
  }, [reload])

  const send = useCallback((text: string) => {
    const { phase } = chat.getState()
    if (phase === 'idle' || phase === 'ready') return void chat.send(text)
    setDraft(text)
    toast('Claudeが答え終わったら、入力欄の文を送ってください')
  }, [])

  const ui = useMemo<Ui | null>(() => snapshot && { snapshot, view, go: setView, reload, ask: setDraft, send }, [snapshot, view, reload, send])
  if (!ready) return null
  if (!ui || !snapshot) return <><Welcome error={error} onOpen={open} /><Toaster /></>

  const topic = 'id' in view && view.name === 'topic' ? snapshot.topics.find((t) => t.id === view.id) : undefined
  const original = view.name === 'original' ? snapshot.items.find((i) => i.id === view.id) : undefined
  const content =
    view.name === 'data' ? <DataView id={view.id} />
    : view.name === 'sources' ? <SourcesView />
    : view.name === 'settings' ? <SettingsView onOpen={open} />
    : topic ? <TopicView topic={topic} tab={view.name === 'topic' ? view.tab : undefined} />
    : original ? <OriginalView key={original.id} item={original} />
    : <Home />

  // 選んでいるものと、マウスを載せただけのものを見分けられるようにする
  const item = (active: boolean) => cn(
    'flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring/50',
    active ? 'bg-sidebar-accent font-medium' : 'hover:bg-sidebar-accent/50',
  )
  const link = ({ view: target, label, icon: Icon }: (typeof NAV)[number]) => (
    <button key={label} className={item(view.name === target.name)}
      aria-current={view.name === target.name ? 'page' : undefined} onClick={() => setView(target)}>
      <Icon className="text-muted-foreground size-4" />{label}
    </button>
  )
  return (
    <UiContext value={ui}>
      <TooltipProvider delayDuration={300}>
        <ResizablePanelGroup orientation="horizontal">
          {/* 原本を見ている間は、ページを広く見せるためにメニューを隠す */}
          {!original && <><ResizablePanel id="nav" defaultSize="15rem" minSize="11rem" maxSize="22rem">
            <nav aria-label="メニュー" className="bg-sidebar flex h-full flex-col">
              <div className="flex h-12 items-center gap-2 px-4 text-base font-semibold tracking-tight"><Logo className="text-primary size-6" />optree</div>
              <div className="grid gap-0.5 px-2">
                {NAV.map(link)}
              </div>
              <h2 className="text-muted-foreground mt-5 px-4 text-xs font-medium">トピック</h2>
              <div className="mt-1 min-h-0 flex-1 overflow-auto px-2 pb-3">
                {snapshot.topics.map((t) => (
                  <button key={t.id} className={item(topic?.id === t.id)}
                    aria-current={topic?.id === t.id ? 'page' : undefined} onClick={() => setView({ name: 'topic', id: t.id })}>
                    <span className="truncate" title={t.title}>{t.title}</span>
                  </button>
                ))}
              </div>
              <div className="border-t p-2">{link({ view: { name: 'settings' }, label: '設定', icon: SettingsIcon })}</div>
            </nav>
          </ResizablePanel>
          <ResizableHandle /></>}
          <ResizablePanel id="main" minSize="30rem"><main className="h-full">{content}</main></ResizablePanel>
          <ResizableHandle />
          <ResizablePanel id="chat" defaultSize="23rem" minSize="17rem" maxSize="40rem"><ChatPanel chat={chat} draft={draft} setDraft={setDraft} /></ResizablePanel>
        </ResizablePanelGroup>
        {/* チャットの入力欄に重ならない高さに出す */}
        <Toaster position="bottom-right" offset={{ bottom: 116 }} />
      </TooltipProvider>
    </UiContext>
  )
}
