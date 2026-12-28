import { ArrowUpIcon, SquareIcon, SquarePenIcon } from 'lucide-react'
import { Fragment, useContext, useEffect, useRef, useSyncExternalStore, type KeyboardEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import type { Chat, Choice, Entry, Permission } from '@/lib/chat'
import { UiContext } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { Logo } from './logo'
import { Markdown } from './markdown'
import { nameOf } from './parts'

const TOOL_NAMES: Record<string, string> = {
  search: 'ノードをさがす', get: 'ノードを読む', show: '画面を開く', read_original: '原本を読む', add_highlights: '注意点の候補を付ける',
  add_topic: 'トピックを加える', add_info: '情報を加える', add_source: '情報源を加える', add_position: '立場を加える', update: 'ノードを直す',
  link: 'ノードをつなぐ', unlink: 'つながりを外す', save_opinion: '自分の意見を保存する',
}
const FIELD_NAMES: Record<string, string> = {
  text: '言葉', topic: 'トピック', kind: '種類', type: '区別', reliability: '信頼度', source: '情報源', title: '題名', body: '内容', date: '日付',
  url: 'URL', id: '番号', view: '考え', reason: '理由', doubt: '迷っていること', change: '前回から変わったこと', parent: '枝を出す元',
  refs: '根拠', review: '次に見直す日', who: 'だれの立場か', provides: '取れる情報', from: 'つなぐ元', to: 'つなぐ先',
  category: '分類', next: '次の動き', command: 'コマンド', file_path: 'ファイル',
}
const NOTHING: Entry = { type: 'notice', id: '', text: '' }
const OPTION_NAMES: Record<string, string> = {
  allow_once: '許可する', allow_always: '今後も許可する', reject_once: '断る', reject_always: '今後も断る',
}

const ORDER = Object.keys(OPTION_NAMES)

const label = (tool: string, title: string) => TOOL_NAMES[tool.replace(/^mcp__optree__/, '')] ?? title

const show = (value: unknown) => {
  if (typeof value === 'string') return value
  if (Array.isArray(value) && value.every((v) => typeof v === 'string')) return value.join('、')
  return JSON.stringify(value, null, 1)
}

function Inputs({ input }: { input: unknown }) {
  const ui = useContext(UiContext)
  // 番号だけでは確かめられないので、名前を添える
  const name = (value: unknown) =>
    [value].flat().flatMap((id) => (typeof id === 'string' && ui?.graph.byId.get(id)) || []).map(nameOf).join('、')
  if (!input || typeof input !== 'object') return null
  const rows = Object.entries(input).filter(([, v]) => v !== '' && v != null)
  return (
    <dl className="mt-2 grid max-h-72 gap-2 overflow-auto">
      {rows.map(([key, value]) => (
        <div key={key}>
          <dt className="text-muted-foreground text-xs">{FIELD_NAMES[key] ?? key}</dt>
          <dd className="wrap-anywhere whitespace-pre-wrap">{show(value)}{name(value) && <span className="text-muted-foreground block">{name(value)}</span>}</dd>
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
        {ORDER.flatMap((kind) => permission.options.filter((o) => o.kind === kind)).map((o) => (
          <Button key={o.optionId} size="sm" variant={o.kind === 'allow_once' ? 'default' : 'outline'} onClick={() => permission.answer(o.optionId)}>
            {OPTION_NAMES[o.kind] ?? o.name}
          </Button>
        ))}
      </div>
    </div>
  )
}

function Choices({ choices, onChoose }: { choices: Choice[]; onChoose: (choice: Choice) => void }) {
  return (
    <div className="flex flex-wrap gap-2">
      {choices.map((c) => <Button key={c.label} size="sm" variant="outline" className="h-auto min-h-8 py-1.5 text-left whitespace-normal" onClick={() => onChoose(c)}>{c.label}</Button>)}
    </div>
  )
}

/** 候補を出す道具は、記録ではなくボタンとして見せる */
const isOffer = (entry: Entry) => entry.type === 'tool' && entry.tool === 'mcp__optree__offer'

function choicesOf(entry: Entry): Choice[] {
  if (entry.type === 'optree') return entry.choices
  if (!isOffer(entry) || entry.type !== 'tool') return []
  const options = (entry.input as { options?: unknown } | null)?.options
  return Array.isArray(options) ? options.filter((o) => typeof o === 'string').map((label) => ({ label })) : []
}

function Line({ entry }: { entry: Entry }) {
  switch (entry.type) {
    case 'user': return <div className="bg-muted ml-8 rounded-lg px-3 py-2 whitespace-pre-wrap wrap-anywhere">{entry.text}</div>
    case 'optree': return <div><p className="text-muted-foreground mb-1 flex items-center gap-1.5 text-xs"><Logo className="text-primary size-4" />optree</p><Markdown text={entry.text} /></div>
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

export function ChatPanel({ chat, draft, setDraft, onRestart }: {
  chat: Chat
  draft: string
  setDraft: (text: string) => void
  onRestart: () => void
}) {
  const state = useSyncExternalStore(chat.subscribe, chat.getState)
  const end = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  const ui = useContext(UiContext)
  // 答えのボタンは、利用者が次の言葉を送るまで出しておく
  const since = state.entries.slice(state.entries.findLastIndex((e) => e.type === 'user') + 1)
  const choices = choicesOf(since.findLast((e) => choicesOf(e).length > 0) ?? since[0] ?? NOTHING)
  const busy = state.phase === 'working' || state.phase === 'starting'
  // 上を読み返している間は、勝手に下へ動かさない
  useEffect(() => { if (follow.current) end.current?.scrollIntoView() }, [state])

  const send = () => {
    const text = draft.trim()
    if (!text || busy) return
    follow.current = true
    setDraft('')
    chat.enter(text)
  }
  const onKeyDown = (event: KeyboardEvent) => {
    // 日本語の変換を確定するEnterでは送らない(SafariはkeyCode 229で分かる)
    if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing || event.keyCode === 229) return
    event.preventDefault()
    send()
  }

  return (
    <section aria-label="チャット" className="flex h-full flex-col">
      <header className="flex h-12 items-center justify-between border-b pr-2 pl-4">
        <h2 className="font-semibold">チャット</h2>
        <Button size="icon-sm" variant="ghost" aria-label="新しいチャット" title="新しいチャット" onClick={onRestart}><SquarePenIcon /></Button>
      </header>
      <div ref={list} className="min-h-0 flex-1 overflow-auto px-4 py-4"
        onScroll={() => { const l = list.current!; follow.current = l.scrollHeight - l.scrollTop - l.clientHeight < 60 }}>
        <div className="grid gap-4 [&>*]:min-w-0" aria-live="polite">
          {state.entries.filter((e) => !isOffer(e)).map((e, i, all) => (
            <Fragment key={e.id}>
              {all[i - 1]?.type === 'user' && e.type !== 'optree' && e.type !== 'user' && <p className="text-muted-foreground -mb-3 text-xs">Claude</p>}
              <Line entry={e} />
            </Fragment>
          ))}
          {!busy && !state.permission && choices.length > 0 && <Choices choices={choices} onChoose={(c) => { follow.current = true; chat.choose(c) }} />}
          {state.permission && <Ask permission={state.permission} />}
          {state.phase === 'starting' && <p className="text-muted-foreground">Claudeにつないでいます</p>}
          {state.loggedOut && <p role="alert">Claudeにログインしていません。ターミナルで <code className="bg-muted rounded px-1">claude</code> を起動してログインし、右上のボタンで新しいチャットを始めてください。</p>}
          {state.error && <p role="alert" className="text-destructive break-words whitespace-pre-wrap">{state.error}</p>}
          <div ref={end} />
        </div>
      </div>
      <div className="border-t p-3">
        <div className="relative">
          <Textarea aria-label="チャットに書く" placeholder={ui ? '聞きたいこと、したいことを書く' : '答えを書く'} rows={3} className="max-h-60 resize-none pr-12"
            value={draft} onChange={(e) => setDraft(e.target.value)} onKeyDown={onKeyDown} />
          {state.phase === 'working'
            ? <Button size="icon-sm" className="absolute right-2 bottom-2" aria-label="止める" onClick={() => chat.cancel()}><SquareIcon /></Button>
            : <Button size="icon-sm" className="absolute right-2 bottom-2" aria-label="送る" disabled={busy || !draft.trim()} onClick={send}><ArrowUpIcon /></Button>}
        </div>
      </div>
    </section>
  )
}
