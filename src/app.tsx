import { listen } from '@tauri-apps/api/event'
import { ChevronRightIcon, PanelLeftCloseIcon, PanelLeftOpenIcon } from 'lucide-react'
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { toast } from 'sonner'
import { ChatPanel } from '@/components/chat-panel'
import { Logo } from '@/components/logo'
import { Sidebar } from '@/components/sidebar'
import { Tree } from '@/components/tree'
import { Button } from '@/components/ui/button'
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { api, type Node, type Snapshot } from '@/lib/api'
import { Chat } from '@/lib/chat'
import { graphOf, nameOf, type Graph } from '@/lib/graph'
import { askFolder, greet, remember, type Host } from '@/lib/guide'
import { tauriTransport } from '@/lib/transport'
import { UiContext, type Ui, type View } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { CandidatesView } from '@/views/candidates'
import { NodeView } from '@/views/node'
import { LibraryView } from '@/views/library'
import { OriginalView } from '@/views/original'
import { ProfileView } from '@/views/profile'
import { SettingsView } from '@/views/settings'

const chat = new Chat(tauriTransport)
const HOME: View = { name: 'tree' }

const keyOf = (view: View) => `${view.name}:${'id' in view ? (view.id ?? '') : ''}`

/** 上に重ねる。もう重なっている画面なら、そこまで戻る */
function push(stack: View[], view: View) {
  const at = stack.findIndex((v) => keyOf(v) === keyOf(view))
  return at >= 0 ? stack.slice(0, at + 1) : [...stack, view]
}

/** チャットのClaudeから届いた「この画面を開いて」を、画面の移動に直す */
function commandToView({ view, id }: { view: string; id: string }): View | null {
  switch (view) {
    case 'home': return HOME
    case 'library': case 'profile': case 'candidates': return { name: view }
    case 'tree': case 'node': case 'original': return { name: view, id }
    default: return null
  }
}

function titleOf(view: View, graph: Graph) {
  if (view.name === 'settings') return '設定'
  if (view.name === 'library') return 'ライブラリ'
  if (view.name === 'profile') return 'プロフィール'
  if (view.name === 'candidates') return 'トピックの候補'
  const node = view.id ? graph.byId.get(view.id) : undefined
  if (!node) return 'ツリー'
  return view.name === 'tree' ? `${nameOf(node)}のツリー` : view.name === 'original' ? '原本' : nameOf(node)
}

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null)
  const [stack, setStack] = useState<View[]>([HOME])
  const [chatOpen, setChatOpen] = useState(true)
  const [draft, setDraft] = useState('')
  const [detached, setDetached] = useState<string | null>(null)
  const [words, setWords] = useState('')
  const graph = useMemo(() => snapshot && graphOf(snapshot), [snapshot])

  // 消されたノードの画面は片付ける
  const shown = stack.filter((v) => !('id' in v) || !v.id || graph?.byId.has(v.id))
  const view = shown.at(-1) ?? HOME

  const go = useCallback((next: View) => setStack((s) => push(s, next)), [])
  /** メニューから開くときは、重ねた画面を片付ける。ツリー、ライブラリ、プロフィール、候補は、一番下の画面になる */
  const start = useCallback((next: View) => setStack(['library', 'profile', 'candidates'].includes(next.name) ? [next] : push([HOME], next)), [])

  const reload = useCallback(async () => {
    try {
      setSnapshot(await api.refresh())
    } catch (e) {
      toast.error(String(e))
    }
  }, [])

  const host = useRef<Host>(null!)
  const open = useCallback(async (run: () => Promise<Snapshot | null>, first = false) => {
    try {
      const next = await run()
      if (!next) return askFolder(host.current)
      await chat.reset()
      setSnapshot(next)
      setStack([HOME])
      await greet(host.current, next, !first)
    } catch (e) {
      // 前のフォルダが見つからないときも、チャットの続きで選び直せる
      askFolder(host.current, String(e))
    }
  }, [])
  host.current ??= { chat, go: start, open: (run) => void open(run) }

  const opened = useRef(false)
  useEffect(() => {
    if (opened.current) return
    opened.current = true
    void open(api.openLast, true)
  }, [open])
  useEffect(() => {
    const stops = [
      listen('data-changed', () => void reload()),
      listen<{ view: string; id: string }>('ui-command', async ({ payload }) => {
        const next = commandToView(payload)
        if (!next) return
        // 加えたばかりのノードを開くことがあるので、先に読み直す
        await reload()
        go(next)
      }),
    ]
    return () => stops.forEach((s) => void s.then((stop) => stop()))
  }, [reload, go])

  // いま見ているノードの話として送り、「これ」で通じるようにする。入力欄で外したら、別の画面を開くまでは付けない
  const current = graph && 'id' in view && view.id ? graph.byId.get(view.id) : undefined
  const about = current && detached !== keyOf(view) ? current : null
  const topicId = current && (graph?.homes(current)[0] ?? current).id
  useEffect(() => { setDetached((key) => (key === keyOf(view) ? key : null)) }, [view])
  useEffect(() => {
    if (snapshot && topicId && graph?.byId.get(topicId)?.kind === 'トピック') remember(snapshot.root, topicId)
  }, [graph, snapshot, topicId])
  chat.scene = (text) => {
    const line = (n: Node) => `${n.id} ${n.kind}「${n.title}」`
    const shape = view.name === 'original' ? '原本' : view.name === 'tree' ? 'ツリー' : '中身'
    return {
      about: about ? nameOf(about) : undefined,
      lines: [
        ...(about ? [`いま話しているもの: ${line(about)}(${shape}を開いている)`] : []),
        ...(graph?.mentioned(text) ?? []).map((n) => `文中の「@${nameOf(n)}」: ${line(n)}`),
      ],
    }
  }

  const send = useCallback((text: string) => {
    setChatOpen(true)
    const { phase } = chat.getState()
    if (phase === 'idle' || phase === 'ready') return void chat.send(text)
    setDraft(text)
    toast('Claudeが答え終わったら、入力欄の文を送ってください')
  }, [])

  const ui = useMemo<Ui | null>(
    () => snapshot && graph && { snapshot, graph, view, go, reload, send },
    [snapshot, graph, view, go, reload, send],
  )
  const restart = async () => {
    await chat.reset()
    if (snapshot) await greet(host.current, snapshot, false)
    else askFolder(host.current)
  }

  const render = (v: View) => {
    if (v.name === 'settings') return <SettingsView onOpen={(run) => void open(run)} onPreferences={(text) => chat.tell(`利用者が設定の画面で、好みを次のように直しました。\n${text || '(なし)'}`)} />
    if (v.name === 'profile') return <ProfileView onSaved={() => chat.tell('利用者が画面でプロフィールを直しました。前に読んだ内容は使わず、要るときに get_profile で読み直してください。')} />
    if (v.name === 'library') return <LibraryView />
    if (v.name === 'candidates') return <CandidatesView />
    const node = v.id ? graph!.byId.get(v.id) : undefined
    if (!node) return <Tree />
    return v.name === 'tree' ? <Tree node={node} /> : v.name === 'node' ? <NodeView node={node} /> : <OriginalView key={node.id} item={node} />
  }

  return (
    <UiContext value={ui}>
      <TooltipProvider delayDuration={300}>
        <ResizablePanelGroup orientation="horizontal">
          {/* 原本を見ている間は、ページを広く見せるためにメニューを隠す */}
          {view.name !== 'original' && <>
            <ResizablePanel id="nav" defaultSize="14rem" minSize="11rem" maxSize="22rem"><Sidebar ui={ui} start={start} text={words} setText={setWords} /></ResizablePanel>
            <ResizableHandle />
          </>}
          {chatOpen && <>
            <ResizablePanel id="chat" defaultSize="24rem" minSize="18rem" maxSize="44rem"><ChatPanel chat={chat} draft={draft} setDraft={setDraft} about={about} onDetach={() => setDetached(keyOf(view))} onRestart={restart} /></ResizablePanel>
            <ResizableHandle />
          </>}
          <ResizablePanel id="main" minSize="26rem">
            <main className="flex h-full flex-col">
              <header className="flex h-12 shrink-0 items-center gap-1 border-b px-2">
                <Button size="icon-sm" variant="ghost" aria-label={chatOpen ? 'チャットを閉じる' : 'チャットを開く'} title={chatOpen ? 'チャットを閉じる' : 'チャットを開く'}
                  aria-expanded={chatOpen} onClick={() => setChatOpen(!chatOpen)}>
                  {chatOpen ? <PanelLeftCloseIcon /> : <PanelLeftOpenIcon />}
                </Button>
                {ui && (
                  <ol aria-label="重なっている画面" className="flex min-w-0 flex-1 items-center gap-1">
                    {shown.map((v, i) => {
                      const last = i === shown.length - 1
                      return (
                        <Fragment key={keyOf(v)}>
                          {i > 0 && <ChevronRightIcon className="text-muted-foreground size-3.5 shrink-0" aria-hidden />}
                          <li className={cn('min-w-0', last ? 'shrink' : 'shrink-[4]')}>
                            <button disabled={last} aria-current={last ? 'page' : undefined} title={titleOf(v, ui.graph)}
                              className={cn('focus-visible:ring-ring/50 block w-full truncate rounded px-1 outline-none focus-visible:ring-2', last ? 'font-medium' : 'text-muted-foreground hover:text-foreground')}
                              onClick={() => setStack(shown.slice(0, i + 1))}>{titleOf(v, ui.graph)}</button>
                          </li>
                        </Fragment>
                      )
                    })}
                  </ol>
                )}
              </header>
              <div className="relative min-h-0 flex-1">
                {!ui ? <Before /> : shown.map((v, i) => {
                  const top = i === shown.length - 1
                  // 下の画面は、開いた枝や読んでいた位置を保つために残す。原本は別の窓を重ねるので、一番上のときだけ出す
                  if (!top && v.name === 'original') return null
                  return <div key={keyOf(v)} className={cn('bg-background absolute inset-0', !top && 'invisible')} inert={!top}>{render(v)}</div>
                })}
              </div>
            </main>
          </ResizablePanel>
        </ResizablePanelGroup>
        <Toaster position="bottom-right" />
      </TooltipProvider>
    </UiContext>
  )
}

/** データフォルダを決めるまでのメイン。することはチャットで聞く */
function Before() {
  return (
    <div className="flex h-full items-center justify-center p-10">
      <div className="max-w-sm">
        <Logo className="text-primary mb-5 size-14" />
        <h1 className="text-2xl font-semibold tracking-tight">自分の意見の木を作る</h1>
        <p className="text-muted-foreground mt-3 leading-7">左のチャットに答えていくと、争点ごとの意見とその根拠が、ここに枝になって増えていきます。</p>
      </div>
    </div>
  )
}
