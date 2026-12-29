import { convertFileSrc } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ExternalLinkIcon, EyeIcon, ListTreeIcon, Trash2Icon } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { toast } from 'sonner'
import { Quote } from '@/components/highlights'
import { Markdown } from '@/components/markdown'
import { Choice, KindIcon, NodeRow, Reliability } from '@/components/parts'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { api, RELIABILITIES, SPEAKER_TYPES, TYPES, type Node } from '@/lib/api'
import { isMine, nameOf } from '@/lib/graph'
import { useUi } from '@/lib/ui'

/** 画面に出す項目と、その名前。書いていないものは出さない */
const FACTS: Record<Node['kind'], [key: string, label: string][]> = {
  トピック: [['next', '次の動き'], ['reason', '関わる理由'], ['status', '状態'], ['priority', '優先度'], ['review', '次に見る日']],
  争点: [],
  意見: [['date', 'いつの意見か'], ['status', '状態'], ['review', '次に見直す日']],
  発言者: [],
  根拠: [['date', '日付'], ['retrieved', '取得した日'], ['checked', '自分で確かめた日']],
  情報源: [['provides', '取れる情報'], ['category', '分類']],
}

export function Facts({ node }: { node: Node }) {
  const rows = FACTS[node.kind].filter(([key]) => node.fields[key])
  if (!rows.length) return null
  return (
    <dl className="grid grid-cols-[7.5rem_1fr] gap-x-3 gap-y-1.5">
      {rows.map(([key, label]) => (
        <div key={key} className="contents"><dt className="text-muted-foreground">{label}</dt><dd className="wrap-anywhere">{node.fields[key]}</dd></div>
      ))}
    </dl>
  )
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return <section className="mt-8"><h2 className="mb-2 font-semibold">{title}</h2>{children}</section>
}

const Rows = ({ nodes }: { nodes: Node[] }) => <ul className="-mx-2">{nodes.map((n) => <li key={n.id}><NodeRow node={n} /></li>)}</ul>

/** 自分の意見の移り変わり。新しいものを上に置き、前の版も消さない */
function Opinions({ opinions }: { opinions: Node[] }) {
  return (
    <ol>
      {opinions.toReversed().map((o) => (
        <li key={o.id} className="relative ml-1 border-l pb-7 pl-6 last:pb-0">
          <span className="bg-primary absolute top-1.5 -left-[5px] size-[9px] rounded-full" aria-hidden />
          <time className="text-muted-foreground tabular-nums">{o.fields.date}</time>
          <Markdown text={o.body} className="opinion mt-1" />
        </li>
      ))}
    </ol>
  )
}

/** 発言者の意見を、争点と答えの組で並べる */
function Spoken({ node }: { node: Node }) {
  const { graph, go } = useUi()
  const spoken = graph.spoken(node.id)
  if (!spoken.length) return <p className="text-muted-foreground leading-6">この発言者の意見は、まだありません。</p>
  const topics = [...new Set(spoken.map(({ homes }) => homes[0]))]
  return topics.map((topic) => (
    <div key={topic?.id ?? ''} className="mt-4 first:mt-0">
      {topic && <button className="text-muted-foreground text-xs underline-offset-4 hover:underline" onClick={() => go({ name: 'tree', id: topic.id })}>{topic.title}</button>}
      <ul className="-mx-2 mt-1">
        {spoken.filter(({ homes }) => homes[0] === topic).map(({ node: opinion, homes }) => (
          <li key={opinion.id}>
            <button className="hover:bg-accent focus-visible:ring-ring/50 grid w-full grid-cols-[minmax(0,2fr)_minmax(0,3fr)] gap-4 rounded-md px-2 py-1.5 text-left leading-6 outline-none focus-visible:ring-2" onClick={() => go({ name: 'node', id: opinion.id })}>
              <span className="text-muted-foreground">{homes[1]?.title}</span>
              <span>{opinion.title}{opinion.fields.date && <span className="text-muted-foreground ml-2 text-xs">{opinion.fields.date}</span>}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  ))
}

function Remove({ node }: { node: Node }) {
  const { graph, reload } = useUi()
  const [open, setOpen] = useState(false)
  const fixed = graph.inside(node)
  const users = graph.from(node.id).filter((n) => n.fixed !== node.id).length
  // 発言者の無い意見を作らないよう、store.rs も断る
  if (node.kind === '発言者' && users) return <p className="text-muted-foreground text-xs leading-5">意見がある発言者は消せません。</p>
  const remove = async () => {
    try {
      await api.removeNode(node.id)
      setOpen(false)
      // この画面は片付き、1つ前の画面に戻る
      toast.success(`${node.kind}「${nameOf(node)}」をゴミ箱(trashフォルダ)に移しました`)
      await reload()
    } catch (e) {
      toast.error(String(e))
    }
  }
  return (
    <>
      <Button size="sm" variant="ghost" className="text-muted-foreground -ml-2.5" onClick={() => setOpen(true)}><Trash2Icon />この{node.kind}を消す</Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{node.kind}「{nameOf(node)}」を消しますか？</DialogTitle>
            <DialogDescription>
              {!fixed.length && `消えるのはこの${node.kind}だけです。`}データフォルダの trash に移します。{users > 0 && `使われている場所${users}件は残り、ここへのつながりだけが外れます。`}{fixed.length > 0 && `この${node.kind}の中にある${node.kind === 'トピック' ? '争点と' : ''}意見、合わせて${fixed.length}件も移します。`}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setOpen(false)}>やめる</Button>
            <Button variant="destructive" onClick={remove}>消す</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}

/** ノードの中身。どの種類も同じ形で、自分から参照しているものと、参照されている場所を見せる */
export function NodeView({ node }: { node: Node }) {
  const { snapshot, graph, go, reload } = useUi()
  const { url, type, reliability } = node.fields
  const opinions = graph.opinions(node.id)
  const highlights = snapshot.highlights.filter((h) => h.item === node.id && !h.candidate)
  const labels = [...new Set(node.refs.map((r) => r.label))].filter((label) => label !== '発言者')
  const speaker = graph.to(node, '発言者')[0]
  const inside = graph.from(node.id).filter((n) => n.fixed === node.id)
  const incoming = node.kind === '発言者' ? [] : graph.from(node.id).filter((n) => n.fixed !== node.id)
  const set = async (key: string, value: string) => {
    try {
      await api.updateNode(node.id, { fields: { [key]: value } })
      await reload()
    } catch (e) {
      toast.error(String(e))
    }
  }
  return (
    <article className="h-full overflow-auto">
      <div className="max-w-3xl px-6 py-5">
        <div className="text-muted-foreground flex items-center gap-1.5 text-xs">
          <KindIcon node={node} className="size-3.5" />{node.kind}<span className="font-mono">{node.id}</span>
          {graph.homes(node).map((home) => (
            <button key={home.id} className="ml-2 truncate underline-offset-4 hover:underline" onClick={() => go({ name: 'node', id: home.id })}>{home.title}</button>
          ))}
        </div>
        <h1 className="mt-1.5 text-xl leading-snug font-semibold">{node.title}</h1>
        <div className="mt-4 flex flex-wrap items-center gap-2">
          {node.kind === '根拠' && url && <Button size="sm" onClick={() => go({ name: 'original', id: node.id })}><EyeIcon />原本を見る</Button>}
          {(node.kind === '情報源' || node.kind === '発言者') && url && <Button size="sm" variant="outline" onClick={() => openUrl(url)}><ExternalLinkIcon />{node.kind === '発言者' ? '公式のページ' : 'ブラウザで開く'}</Button>}
          {(node.kind === 'トピック' || node.kind === '争点' || node.refs.length > 0) && node.kind !== '発言者' && <Button size="sm" variant="outline" onClick={() => go({ name: 'tree', id: node.id })}><ListTreeIcon />ツリーで見る</Button>}
          {speaker && <Button size="sm" variant="outline" onClick={() => go({ name: 'node', id: speaker.id })}><KindIcon node={speaker} />{speaker.title}</Button>}
          {node.kind === '発言者' && <Choice label="組織か人か" value={type} onChange={(v) => set('type', v)} options={SPEAKER_TYPES.map((v) => ({ value: v, label: v }))} />}
          {node.kind === '根拠' && <>
            <Choice label="区別" value={type} onChange={(v) => set('type', v)} options={TYPES.map((v) => ({ value: v, label: v }))} />
            {type !== 'まとめ' && <Choice label="信頼度" value={reliability} onChange={(v) => set('reliability', v)} options={RELIABILITIES.map((v) => ({ value: v, label: `信頼度${v}` }))} />}
          </>}
          {node.kind !== '根拠' && reliability && <Reliability level={reliability} />}
        </div>
        <div className="mt-5"><Facts node={node} /></div>
        {node.body && <Markdown text={node.body} className={isMine(node) ? 'opinion mt-6' : 'mt-6'} />}
        {highlights.length > 0 && <Section title="ハイライト"><ul className="grid gap-3">{highlights.map((h) => <li key={h.id}><Quote highlight={h} /></li>)}</ul></Section>}
        {node.image && (
          <figure className="mt-6">
            <img className="max-h-[32rem] rounded-lg border object-contain object-left-top" alt={`${node.title} の画面`} src={convertFileSrc(`${snapshot.root}/${node.image}`)} />
          </figure>
        )}
        {node.kind === '発言者' && <Section title={`意見 ${graph.from(node.id, '意見').length}`}><Spoken node={node} /></Section>}
        {node.kind === '争点' && (
          <Section title="自分の意見">
            {opinions.length ? <Opinions opinions={opinions} /> : <p className="text-muted-foreground leading-6">まだ書いていません。チャットで話すと、文面を確かめてから残せます。</p>}
          </Section>
        )}
        {(['争点', '意見'] as const).map((kind) => {
          const nodes = inside.filter((n) => n.kind === kind && !isMine(n))
          return nodes.length > 0 && <Section key={kind} title={`${kind === '意見' ? 'ほかの人の意見' : kind} ${nodes.length}`}><Rows nodes={nodes} /></Section>
        })}
        {labels.map((label) => <Section key={label} title={`${node.kind === 'トピック' && label === '枝' ? '集めた資料' : label} ${graph.to(node, label).length}`}><Rows nodes={graph.to(node, label)} /></Section>)}
        {incoming.length > 0 && <Section title={`使われている場所 ${incoming.length}`}><Rows nodes={incoming} /></Section>}
        {/* 開くボタンと取り違えないよう、読み終わりに離して置く */}
        <div className="mt-10 border-t pt-4"><Remove node={node} /></div>
      </div>
    </article>
  )
}
