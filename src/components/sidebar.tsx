import { CircleUserIcon, LibraryIcon, ListIcon, SearchIcon, SettingsIcon, SproutIcon, TreesIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Input } from '@/components/ui/input'
import { api, KINDS, type Node } from '@/lib/api'
import type { Ui, View } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { Logo } from './logo'
import { NodeRow } from './parts'

// 選んでいるものと、マウスを載せただけのものを見分けられるようにする
const item = (active: boolean) => cn(
  'flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring/50',
  active ? 'bg-sidebar-accent font-medium' : 'hover:bg-sidebar-accent/50',
)

function useSearch(ui: Ui | null, text: string) {
  const [found, setFound] = useState<Node[] | null>(null)
  useEffect(() => {
    if (!ui || !text.trim()) return setFound(null)
    let live = true
    const timer = setTimeout(() => {
      api.search({ text, limit: 100 }).then(
        (ids) => live && setFound(ids.flatMap((id) => ui.graph.byId.get(id) ?? [])),
        (e) => live && toast.error(String(e)),
      )
    }, 120)
    return () => { live = false; clearTimeout(timer) }
  }, [ui?.graph, text])
  return found
}

function Topics({ ui, start }: { ui: Ui; start: (view: View) => void }) {
  return ui.graph.topics().map((node) => {
    const active = 'id' in ui.view && ui.view.id === node.id
    return (
      <li key={node.id}>
        <button className={item(active)} aria-current={active ? 'page' : undefined} onClick={() => start({ name: 'tree', id: node.id })}>
          <SproutIcon className="text-muted-foreground size-4 shrink-0" /><span className="truncate" title={node.title}>{node.title}</span>
        </button>
      </li>
    )
  })
}

/** 左のメニュー。start は、メインに重ねた画面を片付けて開く */
export function Sidebar({ ui, start, text, setText }: {
  ui: Ui | null
  start: (view: View) => void
  /** さがす言葉。原本を見てメニューが隠れても残す */
  text: string
  setText: (text: string) => void
}) {
  const found = useSearch(ui, text)
  return (
    <nav aria-label="メニュー" className="bg-sidebar flex h-full flex-col">
      <div className="flex h-12 shrink-0 items-center gap-2 px-4 text-base font-semibold tracking-tight"><Logo className="text-primary size-6" />optree</div>
      {ui && <>
        <div className="relative px-2">
          <SearchIcon className="text-muted-foreground absolute top-2 left-4.5 size-4" />
          <Input type="search" aria-label="さがす" placeholder="さがす" className="bg-background h-8 pl-8" value={text} onChange={(e) => setText(e.target.value)} />
        </div>
        <div className="mt-3 min-h-0 flex-1 overflow-auto px-2 pb-3">
          {found ? <>
            {!found.length && <p className="text-muted-foreground px-2">見つかりません。</p>}
            {KINDS.map((kind) => {
              const nodes = found.filter((n) => n.kind === kind)
              return nodes.length > 0 && (
                <section key={kind} className="mb-3">
                  <h2 className="text-muted-foreground px-2 pb-1 text-xs font-medium">{kind} {nodes.length}</h2>
                  {nodes.map((n) => <NodeRow key={n.id} node={n} current={ui.view.name === 'node' && ui.view.id === n.id} />)}
                </section>
              )
            })}
          </> : <>
            <button className={item(ui.view.name === 'tree' && !ui.view.id)} aria-current={ui.view.name === 'tree' && !ui.view.id ? 'page' : undefined} onClick={() => start({ name: 'tree' })}>
              <TreesIcon className="text-muted-foreground size-4" />ツリー
            </button>
            <button className={item(ui.view.name === 'library')} aria-current={ui.view.name === 'library' ? 'page' : undefined} onClick={() => start({ name: 'library' })}>
              <LibraryIcon className="text-muted-foreground size-4" />ライブラリ
            </button>
            <button className={item(ui.view.name === 'profile')} aria-current={ui.view.name === 'profile' ? 'page' : undefined} onClick={() => start({ name: 'profile' })}>
              <CircleUserIcon className="text-muted-foreground size-4" />プロフィール
            </button>
            {ui.snapshot.candidates.length > 0 && (
              <button className={item(ui.view.name === 'candidates')} aria-current={ui.view.name === 'candidates' ? 'page' : undefined} onClick={() => start({ name: 'candidates' })}>
                <ListIcon className="text-muted-foreground size-4" />トピックの候補
              </button>
            )}
            {ui.graph.topics().length > 0 && <h2 className="text-muted-foreground mt-4 px-2 pb-1 text-xs font-medium">トピック</h2>}
            <ul><Topics ui={ui} start={start} /></ul>
          </>}
        </div>
        <div className="border-t p-2">
          <button className={item(ui.view.name === 'settings')} aria-current={ui.view.name === 'settings' ? 'page' : undefined} onClick={() => start({ name: 'settings' })}>
            <SettingsIcon className="text-muted-foreground size-4" />設定
          </button>
        </div>
      </>}
    </nav>
  )
}
