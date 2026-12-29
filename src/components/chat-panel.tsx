import { SquarePenIcon } from 'lucide-react'
import { Fragment, useContext, useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { Button } from '@/components/ui/button'
import type { Node } from '@/lib/api'
import type { Chat, Choice, Entry, Permission } from '@/lib/chat'
import { nameOf } from '@/lib/graph'
import { UiContext } from '@/lib/ui'
import { Composer } from './composer'
import { Logo } from './logo'
import { Markdown } from './markdown'

/** 道具の名前。終わったときと、している間 */
const TOOL_NAMES: Record<string, [string, string]> = {
  search: ['ノードをさがす', 'ノードをさがしています'], get: ['ノードを読む', 'ノードを読んでいます'],
  show: ['画面を開く', '画面を開いています'], offer: ['答えの候補を出す', '答えの候補を考えています'],
  read_original: ['原本を読む', '原本を読んでいます'], add_highlights: ['注意点の候補を付ける', '注意点の候補を付けています'],
  add_topic: ['トピックを加える', 'トピックを加えています'], add_basis: ['根拠を加える', '根拠を加えています'],
  add_issue: ['争点を加える', '争点を加えています'], move_to_issue: ['別の争点に移す', '別の争点に移しています'],
  add_source: ['情報源を加える', '情報源を加えています'], add_opinion: ['ほかの人の意見を加える', 'ほかの人の意見を加えています'],
  add_speaker: ['発言者を加える', '発言者を加えています'],
  get_profile: ['プロフィールを読む', 'プロフィールを読んでいます'], save_profile: ['プロフィールをこのPCに残す', 'プロフィールを残しています'],
  get_candidates: ['トピックの候補を読む', 'トピックの候補を読んでいます'], add_candidates: ['トピックの候補を足す', 'トピックの候補を足しています'],
  update: ['ノードを直す', 'ノードを直しています'], link: ['ノードをつなぐ', 'ノードをつないでいます'], unlink: ['つながりを外す', 'つながりを外しています'],
  save_my_opinion: ['自分の意見を保存する', '自分の意見を保存しています'], set_preference: ['好みを残す', '好みを残しています'],
  Skill: ['手順を読む', '手順を確かめています'], WebSearch: ['ウェブで探す', 'ウェブで探しています'],
  WebFetch: ['ページを読む', 'ページを読んでいます'], Read: ['ファイルを読む', 'ファイルを読んでいます'],
}
const FIELD_NAMES: Record<string, string> = {
  text: '内容', topic: 'トピック', issue: '争点', ids: '移すもの', kind: '種類', type: '区別', reliability: '信頼度', source: '情報源', title: '題名', body: '内容', date: '日付',
  url: 'URL', id: '番号', view: '考え', reason: '理由', doubt: '迷っていること', change: '前回から変わったこと', parent: '枝を出す元',
  refs: '根拠', review: '次に見直す日', speaker: '発言者', area: '住民票のある場所', age: '年齢', gender: '性別', family: '家族構成', work: '仕事', items: '候補', provides: '取れる情報', from: 'つなぐ元', to: 'つなぐ先',
  category: '分類', next: '次の動き', command: 'コマンド', file_path: 'ファイル', replaces: '前の書き方', skill: '手順', query: '探す言葉', prompt: '読み取ること',
}
const NOTHING: Entry = { type: 'notice', id: '', text: '' }
const OPTION_NAMES: Record<string, string> = {
  allow_once: '許可する', allow_always: '今後も許可する', reject_once: '断る', reject_always: '今後も断る',
}

const ORDER = Object.keys(OPTION_NAMES)

const namesOf = (tool: string) => TOOL_NAMES[tool.replace(/^mcp__optree__/, '')]
const label = (tool: string, title: string) => namesOf(tool)?.[0] ?? title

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
    case 'user': return (
      <div className="bg-muted ml-8 rounded-lg px-3 py-2 whitespace-pre-wrap wrap-anywhere">
        {entry.about && <span className="text-primary mr-1.5 text-xs">@{entry.about}</span>}{entry.text}
      </div>
    )
    case 'optree': return <div><p className="text-muted-foreground mb-1 flex items-center gap-1.5 text-xs"><Logo className="text-primary size-4" />optree</p><Markdown text={entry.text} /></div>
    case 'agent': return <Markdown text={entry.text} />
    case 'notice': return <p className="text-muted-foreground">{entry.text}</p>
  }
}

type Step = Extract<Entry, { type: 'tool' }> | Extract<Entry, { type: 'thought' | 'agent' | 'notice' }>
const isDone = (e: Step) => e.type !== 'tool' || e.status === 'completed' || e.status === 'failed'

/** 終わった作業。1つにまとめて閉じておき、開くと1つずつ見られる */
function Works({ steps }: { steps: Step[] }) {
  const failed = steps.filter((e) => e.type === 'tool' && e.status === 'failed').length
  return (
    <details className="text-muted-foreground text-xs">
      <summary className="cursor-pointer">やったこと {steps.length}件{failed > 0 && `(できなかったもの ${failed}件)`}</summary>
      <div className="mt-2 grid gap-2 border-l pl-3">
        {steps.map((e) => (
          <details key={e.id}>
            <summary className="cursor-pointer">{e.type === 'tool' ? label(e.tool, e.title) : '考えたこと'}{e.type === 'tool' && e.status === 'failed' && '(できませんでした)'}</summary>
            {e.type === 'tool' ? <Inputs input={e.input} /> : <p className="mt-1 whitespace-pre-wrap wrap-anywhere">{e.text}</p>}
          </details>
        ))}
      </div>
    </details>
  )
}

/** いまやっていることを1行で出す */
function Doing({ text, began }: { text: string; began: number }) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  return (
    <p className="text-muted-foreground flex items-center gap-2.5" aria-live="off">
      <span className="flex gap-1" aria-hidden>
        {[0, 1, 2].map((i) => <span key={i} className="dot bg-primary size-1.5 rounded-full" style={{ animationDelay: `${i * 0.16}s` }} />)}
      </span>
      {text}
      <span className="text-xs tabular-nums">{Math.max(0, Math.round((now - began) / 1000))}秒</span>
    </p>
  )
}

function doingOf(entries: Entry[], starting: boolean) {
  if (starting) return 'Claudeにつないでいます'
  const last = entries.at(-1)
  const tool = entries.findLast((e) => e.type === 'tool' && !isDone(e))
  if (tool?.type === 'tool') return namesOf(tool.tool)?.[1] ?? `${tool.title}を使っています`
  return last?.type === 'agent' ? '返事を書いています' : '考えています'
}

/** 利用者の発言ごとに区切り、そのあとの作業を1つにまとめる */
function turnsOf(entries: Entry[]) {
  const turns: { id: string; steps: Step[]; lines: Entry[] }[] = []
  for (const e of entries) {
    if (e.type === 'user' || !turns.length) turns.push({ id: e.id, steps: [], lines: [] })
    const turn = turns.at(-1)!
    if (e.type === 'thought' || e.type === 'tool') {
      if (!isOffer(e) && isDone(e)) turn.steps.push(e)
    } else turn.lines.push(e)
  }
  return turns
}

export function ChatPanel({ chat, draft, setDraft, about, onDetach, onRestart }: {
  chat: Chat
  draft: string
  setDraft: (text: string) => void
  /** いま話しているノード */
  about: Node | null
  onDetach: () => void
  onRestart: () => void
}) {
  const state = useSyncExternalStore(chat.subscribe, chat.getState)
  const end = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  // 答えのボタンは、利用者が次の言葉を送るまで出しておく
  const since = state.entries.slice(state.entries.findLastIndex((e) => e.type === 'user') + 1)
  const choices = choicesOf(since.findLast((e) => choicesOf(e).length > 0) ?? since[0] ?? NOTHING)
  const question = since.findLast((e) => e.type === 'optree' || e.type === 'agent')
  const asksPlace = question !== undefined && 'text' in question && question.text.includes('住民票のある場所')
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

  return (
    <section aria-label="チャット" className="flex h-full flex-col">
      <header className="flex h-12 items-center justify-between border-b pr-2 pl-4">
        <h2 className="font-semibold">チャット</h2>
        <Button size="icon-sm" variant="ghost" aria-label="新しいチャット" title="新しいチャット" onClick={onRestart}><SquarePenIcon /></Button>
      </header>
      <div ref={list} className="min-h-0 flex-1 overflow-auto px-4 py-4"
        onScroll={() => { const l = list.current!; follow.current = l.scrollHeight - l.scrollTop - l.clientHeight < 60 }}>
        <div className="grid gap-4 [&>*]:min-w-0" aria-live="polite">
          {turnsOf(state.entries).map(({ id, steps, lines }) => {
            const [first, ...rest] = lines
            const asked = first?.type === 'user'
            const answers = asked ? rest : lines
            return (
              <Fragment key={id}>
                {asked && <Line entry={first} />}
                {(steps.length > 0 || (asked && answers.some((e) => e.type === 'agent'))) && <p className="text-muted-foreground -mb-3 text-xs">Claude</p>}
                {steps.length > 0 && <Works steps={steps} />}
                {answers.map((e) => <Line key={e.id} entry={e} />)}
              </Fragment>
            )
          })}
          {!busy && !state.permission && choices.length > 0 && <Choices choices={choices} onChoose={(c) => { follow.current = true; chat.choose(c) }} />}
          {state.permission && <Ask permission={state.permission} />}
          {busy && !state.permission && <Doing text={doingOf(since, state.phase === 'starting')} began={state.began} />}
          {state.loggedOut && <p role="alert">Claudeにログインしていません。ターミナルで <code className="bg-muted rounded px-1">claude</code> を起動してログインし、右上のボタンで新しいチャットを始めてください。</p>}
          {state.error && <p role="alert" className="text-destructive break-words whitespace-pre-wrap">{state.error}</p>}
          <div ref={end} />
        </div>
      </div>
      <Composer draft={draft} setDraft={setDraft} phase={state.phase} about={about} asksPlace={asksPlace} onDetach={onDetach} onSend={send} onStop={() => chat.cancel()} />
    </section>
  )
}
