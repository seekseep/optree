import { ArrowUpIcon, SquareIcon, SquarePenIcon } from 'lucide-react'
import { useEffect, useRef, useSyncExternalStore, type KeyboardEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import type { Chat, Entry, Permission } from '@/lib/chat'
import { useUi } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { Markdown } from './markdown'

const TOOL_NAMES: Record<string, string> = {
  search: 'データを検索', get_topic: 'トピックを読む', list_topics: 'トピックの一覧を読む', get_data: 'データを読む',
  list_sources: '情報源の一覧を読む', show: '画面を切り替え', read_original: '原本を読む', add_highlights: '注意点の候補を付ける', add_data: 'データを加える', update_data: 'データを直す',
  add_source: '情報源を加える', add_topic: 'トピックを加える', add_position: '立場を加える', save_opinion: '自分の意見を保存する',
}
const FIELD_NAMES: Record<string, string> = {
  text: '言葉', topic: 'トピック', kind: '種類', reliability: '信頼度', source: '情報源', title: '題名', body: '内容', date: '日付',
  url: 'URL', note: '注意', id: '番号', view: '考え', reason: '理由', doubt: '迷っていること', change: '前回から変わったこと',
  refs: '根拠', next_review: '次に見直す日', holder: 'だれの立場か', stance: '考え方', name: '名前', provides: '取れるデータ',
  category: '分類', slug: 'フォルダ名', priority: '優先度', next: '次の動き', command: 'コマンド', file_path: 'ファイル',
}
const OPTION_NAMES: Record<string, string> = {
  allow_once: '許可する', allow_always: '今後も許可する', reject_once: '断る', reject_always: '今後も断る',
}

const label = (tool: string, title: string) => TOOL_NAMES[tool.replace(/^mcp__optree__/, '')] ?? title

const show = (value: unknown) => {
  if (typeof value === 'string') return value
  if (Array.isArray(value) && value.every((v) => typeof v === 'string')) return value.join('、')
  return JSON.stringify(value, null, 1)
}

function Inputs({ input }: { input: unknown }) {
  const { snapshot } = useUi()
  // 番号だけでは確かめられないので、名前を添える
  const name = (value: unknown) =>
    snapshot.topics.find((t) => t.id === value)?.title ?? snapshot.sources.find((s) => s.id === value)?.name ?? snapshot.items.find((i) => i.id === value)?.title
  if (!input || typeof input !== 'object') return null
  const rows = Object.entries(input).filter(([, v]) => v !== '' && v != null)
  return (
    <dl className="mt-2 grid max-h-72 gap-2 overflow-auto">
      {rows.map(([key, value]) => (
        <div key={key}>
          <dt className="text-muted-foreground text-xs">{FIELD_NAMES[key] ?? key}</dt>
          <dd className="wrap-anywhere whitespace-pre-wrap">{show(value)}{name(value) && ` ${name(value)}`}</dd>
        </div>
      ))}
    </dl>
  )
}

function Ask({ permission }: { permission: Permission }) {
  return (
    <div role="group" aria-label="確認" className="rounded-lg border p-3">
      <p className="font-medium">{label(permission.tool, permission.title)}?</p>
      <Inputs input={permission.input} />
      <div className="mt-3 flex flex-wrap gap-2">
        {permission.options.map((o) => (
          <Button key={o.optionId} size="sm" variant={o.kind === 'allow_once' ? 'default' : 'outline'} onClick={() => permission.answer(o.optionId)}>
            {OPTION_NAMES[o.kind] ?? o.name}
          </Button>
        ))}
      </div>
    </div>
  )
}

function Line({ entry }: { entry: Entry }) {
  switch (entry.type) {
    case 'user': return <div className="bg-muted ml-8 rounded-lg px-3 py-2 whitespace-pre-wrap wrap-anywhere">{entry.text}</div>
    case 'agent': return <Markdown text={entry.text} />
    case 'notice': return <p className="text-muted-foreground">{entry.text}</p>
    case 'thought': return (
      <details className="text-muted-foreground text-xs"><summary className="cursor-pointer">考えたこと</summary><p className="mt-1 whitespace-pre-wrap">{entry.text}</p></details>
    )
    case 'tool': return (
      <details className="text-muted-foreground text-xs">
        <summary className={cn('cursor-pointer', entry.status === 'in_progress' && 'animate-pulse')}>
          {label(entry.tool, entry.title)}{entry.status === 'failed' && '(できませんでした)'}
        </summary>
        <Inputs input={entry.input} />
      </details>
    )
  }
}

export function ChatPanel({ chat, draft, setDraft }: { chat: Chat; draft: string; setDraft: (text: string) => void }) {
  const state = useSyncExternalStore(chat.subscribe, chat.getState)
  const end = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  const busy = state.phase === 'working' || state.phase === 'starting'
  // 上を読み返している間は、勝手に下へ動かさない
  useEffect(() => { if (follow.current) end.current?.scrollIntoView() }, [state])

  const send = () => {
    const text = draft.trim()
    if (!text || busy) return
    follow.current = true
    setDraft('')
    void chat.send(text)
  }
  const onKeyDown = (event: KeyboardEvent) => {
    // 日本語の変換を確定するEnterでは送らない(SafariはkeyCode 229で分かる)
    if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing || event.keyCode === 229) return
    event.preventDefault()
    send()
  }

  return (
    <section aria-label="Claudeとの対話" className="flex h-full flex-col">
      <header className="flex h-12 items-center justify-between border-b pr-2 pl-4">
        <h2 className="font-semibold">Claudeとの対話</h2>
        <Button size="icon-sm" variant="ghost" aria-label="新しい対話" onClick={() => void chat.reset()}><SquarePenIcon /></Button>
      </header>
      <div ref={list} className="min-h-0 flex-1 overflow-auto px-4 py-4"
        onScroll={() => { const l = list.current!; follow.current = l.scrollHeight - l.scrollTop - l.clientHeight < 60 }}>
        <div className="grid gap-4 [&>*]:min-w-0" aria-live="polite">
          {state.entries.length === 0 && (
            <p className="text-muted-foreground leading-6">調べる、違う立場を知る、記録する、画面を開く、を頼めます。意見を決めるのは自分です。</p>
          )}
          {state.entries.map((e) => <Line key={e.id} entry={e} />)}
          {state.permission && <Ask permission={state.permission} />}
          {state.phase === 'starting' && <p className="text-muted-foreground">Claudeにつないでいます</p>}
          {state.loggedOut && <p role="alert">Claudeにログインしていません。ターミナルで <code className="bg-muted rounded px-1">claude</code> を起動してログインし、新しい対話を始めてください。</p>}
          {state.error && <p role="alert" className="text-destructive break-words whitespace-pre-wrap">{state.error}</p>}
          <div ref={end} />
        </div>
      </div>
      <div className="border-t p-3">
        <div className="relative">
          <Textarea aria-label="Claudeへの言葉" placeholder="Claudeに聞く、頼む" rows={3} className="max-h-60 resize-none pr-12"
            value={draft} onChange={(e) => setDraft(e.target.value)} onKeyDown={onKeyDown} />
          {state.phase === 'working'
            ? <Button size="icon-sm" className="absolute right-2 bottom-2" aria-label="止める" onClick={() => chat.cancel()}><SquareIcon /></Button>
            : <Button size="icon-sm" className="absolute right-2 bottom-2" aria-label="送る" disabled={busy || !draft.trim()} onClick={send}><ArrowUpIcon /></Button>}
        </div>
      </div>
    </section>
  )
}
