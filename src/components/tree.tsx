import { ChevronRightIcon } from 'lucide-react'
import { useState } from 'react'
import type { Node, Snapshot } from '@/lib/api'
import type { Graph } from '@/lib/graph'
import { useUi } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { Logo } from './logo'
import { hint, KindIcon, nameOf } from './parts'

/** 木の枝1本。ノードか、同じ仲間をまとめた束 */
type Branch = {
  key: string
  title: string
  note: string
  node?: Node
  /** 発表で確かめていない立場 */
  unsure?: boolean
  open: boolean
  children: Branch[]
}

/** 少なければそのまま並べ、多ければ1つの束にたたむ */
const bundle = (title: string, branches: Branch[], limit = 5): Branch[] =>
  branches.length <= limit ? branches : [{ key: title, title, note: `${branches.length}件`, open: false, children: branches }]

/** above は幹からここまでに通ったノード。つながりが輪になっていても止まる */
function branch(graph: Graph, node: Node, above: Set<string>, open = false): Branch {
  return { key: node.id, title: nameOf(node), note: hint(node), node, open, children: children(graph, node, new Set(above).add(node.id)) }
}

function children(graph: Graph, node: Node, above: Set<string>): Branch[] {
  const next = graph.to(node).filter((n) => !above.has(n.id))
  const grow = (nodes: Node[]) => nodes.map((n) => branch(graph, n, above))
  if (node.kind !== 'トピック') return grow(next)
  const infos = next.filter((n) => n.kind === '情報')
  const stances = graph.stances(node.id).map(({ title, nodes }): Branch => {
    const known = nodes.filter((n) => n.fields.who)
    if (!known.length) return { ...branch(graph, nodes[0], above), unsure: true }
    return { key: `s${title}`, title, note: `${known.length}の人や団体`, open: true, children: known.map((n) => ({ ...branch(graph, n, above), note: n.body.split('\n')[0] })) }
  })
  return [
    ...stances,
    ...grow(next.filter((n) => n.kind === 'トピック')),
    ...bundle('まとめ', grow(infos.filter((n) => n.fields.type === 'まとめ')), 1),
    ...bundle('情報', grow(infos.filter((n) => n.fields.type !== 'まとめ'))),
    ...bundle('情報源', grow(next.filter((n) => n.kind === '情報源'))),
  ]
}

function whole(graph: Graph): Branch[] {
  const none = new Set<string>()
  const sources = graph.nodes.filter((n) => n.kind === '情報源')
  const categoryOf = (n: Node) => n.fields.category || 'その他'
  const loose = graph.nodes.filter((n) => n.kind === '情報' && !graph.from(n.id).length)
  return [
    ...graph.roots().map((n) => branch(graph, n, none)),
    ...bundle('どこにもつながっていない情報', loose.map((n) => branch(graph, n, none)), 0).filter((b) => b.children.length),
    ...bundle('情報源', [...new Set(sources.map(categoryOf))].flatMap((category) => bundle(category, sources.filter((n) => categoryOf(n) === category).map((n) => branch(graph, n, none)), 0)), 0).filter((b) => b.children.length),
  ]
}

function Limb({ limb }: { limb: Branch }) {
  const { go } = useUi()
  const [open, setOpen] = useState(limb.open)
  const { node } = limb
  const more = limb.children.length > 0
  return (
    <li>
      <div className={cn('bg-card flex w-60 shrink-0 items-stretch rounded-lg border', limb.unsure && 'border-dashed')}>
        <button className={cn('hover:bg-accent focus-visible:ring-ring/50 flex min-w-0 flex-1 items-start gap-2 px-3 py-2 text-left outline-none focus-visible:ring-2', more ? 'rounded-l-lg' : 'rounded-lg')}
          onClick={() => (node ? go({ name: 'node', id: node.id }) : setOpen(!open))}>
          {node && <KindIcon node={node} className="mt-0.5 size-4" />}
          <span className="min-w-0 flex-1">
            <span className="line-clamp-3 font-medium" title={limb.title}>{limb.title}</span>
            {limb.note && <span className="text-muted-foreground mt-0.5 line-clamp-2 text-xs">{limb.note}</span>}
          </span>
        </button>
        {more && (
          <button className="hover:bg-accent focus-visible:ring-ring/50 text-muted-foreground flex w-8 shrink-0 items-center justify-center rounded-r-lg outline-none focus-visible:ring-2"
            aria-expanded={open} aria-label={`${limb.title}の先を${open ? 'たたむ' : '開く'}`} onClick={() => setOpen(!open)}>
            <ChevronRightIcon className={cn('size-4 transition-transform', open && 'rotate-90')} />
          </button>
        )}
      </div>
      {more && open && <Limbs limbs={limb.children} />}
    </li>
  )
}

const Limbs = ({ limbs }: { limbs: Branch[] }) => <ul className="branches">{limbs.map((l) => <Limb key={l.key} limb={l} />)}</ul>

const TRUNK = 'bg-primary text-primary-foreground w-52 shrink-0 rounded-xl px-4 py-3 text-left'

/** 左の幹から枝が広がる木。並び順と色に優劣の意味は持たせない */
export function Tree({ node }: { node?: Node }) {
  const { snapshot, graph, go } = useUi()
  const limbs = node ? children(graph, node, new Set([node.id])) : whole(graph)
  const opinion = node?.kind === 'トピック' ? graph.opinions(node.id).at(-1) : undefined
  return (
    <div className="h-full overflow-auto">
      {!node && <Problems snapshot={snapshot} />}
      <div className="tree flex w-max items-start p-6">
        {node ? (
          <button className={cn(TRUNK, 'hover:bg-primary/90 focus-visible:ring-ring/50 outline-none focus-visible:ring-2')} onClick={() => go({ name: 'node', id: node.id })}>
            <span className="block font-medium">{nameOf(node)}</span>
            {node.kind === 'トピック' && (
              <span className="border-primary-foreground/30 mt-2 block border-t pt-2 text-xs leading-5">
                <span className="block opacity-80">いまの考え</span>
                <span className="line-clamp-4">{opinion?.title ?? 'まだ書いていません'}</span>
              </span>
            )}
          </button>
        ) : (
          <div className={cn(TRUNK, 'flex items-center gap-2 font-medium')}><Logo className="size-6 shrink-0" />自分の意見の木</div>
        )}
        {limbs.length > 0
          ? <Limbs limbs={limbs} />
          : <p className="text-muted-foreground max-w-xs pt-1.5 pl-6 leading-7">{node ? 'ここから先の枝はまだありません。チャットで調べると、ここに広がっていきます。' : 'トピックはまだありません。チャットで話すと、ここに枝が増えていきます。'}</p>}
      </div>
    </div>
  )
}

function Problems({ snapshot }: { snapshot: Snapshot }) {
  if (!snapshot.problems.length) return null
  return (
    <div role="alert" className="border-b px-6 py-3">
      <p className="font-medium">直したほうがよいファイルがあります</p>
      <ul className="text-muted-foreground mt-1 max-h-40 overflow-auto">{snapshot.problems.map((p) => <li key={p}>{p}</li>)}</ul>
    </div>
  )
}
