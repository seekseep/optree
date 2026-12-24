import { ChevronRightIcon } from 'lucide-react'
import { useState, type CSSProperties } from 'react'
import { growth, type Branch, type Topic } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { DataRef } from './parts'

function Stance({ branch, mine }: { branch: Branch; mine: boolean }) {
  const [open, setOpen] = useState(true)
  const foldable = branch.holders.length > 0
  return (
    <li>
      <button
        className={cn(
          'bg-card w-52 shrink-0 rounded-lg border px-3 py-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring/50',
          foldable && 'hover:bg-accent', !branch.confirmed && 'border-dashed',
        )}
        onClick={() => setOpen(!open)}
        disabled={!foldable}
        aria-expanded={foldable ? open : undefined}
      >
        <span className="flex items-start gap-1.5">
          <span className="flex-1 font-medium">{branch.stance}</span>
          {foldable && <ChevronRightIcon className={cn('mt-0.5 size-4 shrink-0 transition-transform', open && 'rotate-90')} />}
        </span>
        <span className="text-muted-foreground mt-1 block text-xs">
          {branch.confirmed ? `${branch.holders.length}の立場` : `発表で未確認${branch.refs.length ? `(${branch.refs.join('、')}で確かめる)` : ''}`}
          {mine && '・自分の意見の根拠あり'}
        </span>
      </button>
      {foldable && open && (
        <ul className="branches">
          {branch.holders.map((holder) => (
            <li key={holder.name}>
              <div className="w-72 rounded-lg border px-3 py-2">
                <div className="font-medium">{holder.name}</div>
                {holder.stance !== branch.stance && <p className="text-muted-foreground text-xs">{holder.stance}</p>}
                {holder.reason && <p className="text-muted-foreground mt-0.5 leading-relaxed">{holder.reason}</p>}
                <div className="mt-1.5 flex flex-wrap gap-1">{holder.refs.map((r) => <DataRef key={r} id={r} />)}</div>
              </div>
            </li>
          ))}
        </ul>
      )}
    </li>
  )
}

/** 意見の木。左の幹から、立場、人や団体、根拠へと枝が広がる。並び順と色に優劣の意味は持たせない */
export function OpinionTree({ topic }: { topic: Topic }) {
  const { snapshot, go } = useUi()
  const grown = growth(topic, snapshot)
  const latest = snapshot.opinions.filter((o) => o.topic === topic.id).at(-1)
  if (!topic.branches.length) {
    return <p className="text-muted-foreground p-6">立場はまだありません。「立場を加える」か、チャットで調べるところから始められます。</p>
  }
  return (
    <div className="tree w-max p-6" style={{ '--trunk': `${grown.trunk}px` } as CSSProperties}>
      <div className="flex items-center">
        <button
          className="bg-primary text-primary-foreground hover:bg-primary/90 focus-visible:ring-ring/50 w-48 shrink-0 rounded-xl px-4 py-3 text-left outline-none focus-visible:ring-2"
          onClick={() => go({ name: 'topic', id: topic.id, tab: 'opinion' })}
        >
          <span className="block text-xs opacity-80">自分の意見</span>
          <span className="mt-0.5 line-clamp-4 block font-medium">{latest?.view ?? 'まだ書いていません'}</span>
          <span className="mt-2 block text-xs opacity-80">
            原本{grown.checked}件、立場{grown.known}/{grown.stances}、振り返り{grown.reviews}回
          </span>
        </button>
        <ul className="branches">
          {topic.branches.map((b, i) => (
            <Stance key={i} branch={b} mine={!!latest && b.refs.some((r) => latest.refs.includes(r))} />
          ))}
        </ul>
      </div>
    </div>
  )
}
