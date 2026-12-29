import { ArrowDownIcon, ArrowUpIcon } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Page, Reliability } from '@/components/parts'
import type { Node } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { cn } from '@/lib/utils'

const COLUMNS = [
  { key: 'title', label: '名前' }, { key: 'category', label: '分類' }, { key: 'reliability', label: '信頼度' }, { key: 'used', label: '使っている情報' },
] as const
type Key = (typeof COLUMNS)[number]['key']

/** 情報源だけを、階層なしで並べる */
export function LibraryView() {
  const { graph, go } = useUi()
  const [sort, setSort] = useState<{ key: Key; down: boolean }>({ key: 'title', down: false })
  const rows = useMemo(() => {
    const used = (n: Node) => graph.from(n.id, '情報').length
    const text = (n: Node) => (sort.key === 'title' ? n.title : (n.fields[sort.key] ?? ''))
    const compare = (a: Node, b: Node) => {
      if (sort.key === 'used') return used(a) - used(b)
      // 書いていないものは、向きに関係なく最後に置く
      if (!text(a) !== !text(b)) return (text(a) ? -1 : 1) * (sort.down ? -1 : 1)
      return text(a).localeCompare(text(b), 'ja')
    }
    return graph.nodes.filter((n) => n.kind === '情報源')
      .sort((a, b) => compare(a, b) * (sort.down ? -1 : 1) || a.title.localeCompare(b.title, 'ja'))
      .map((node) => ({ node, used: used(node) }))
  }, [graph, sort])

  return (
    <Page title={<>ライブラリ<span className="text-muted-foreground ml-2 text-sm font-normal">情報源 {rows.length}件</span></>}>
      {!rows.length ? <p className="text-muted-foreground px-6 pt-4 leading-7">情報源はまだありません。チャットで資料を探すと、ここに並びます。</p> : (
        <table className="mt-3 mb-6 w-full">
          <thead>
            <tr>
              {COLUMNS.map(({ key, label }) => {
                const active = sort.key === key
                const Arrow = sort.down ? ArrowDownIcon : ArrowUpIcon
                return (
                  <th key={key} scope="col" aria-sort={active ? (sort.down ? 'descending' : 'ascending') : undefined}
                    className="bg-background text-muted-foreground sticky top-0 border-b px-3 py-2 text-left text-xs font-medium whitespace-nowrap first:pl-6 last:pr-6">
                    <button className="hover:text-foreground focus-visible:ring-ring/50 inline-flex items-center gap-1 rounded outline-none focus-visible:ring-2"
                      onClick={() => setSort({ key, down: active ? !sort.down : key === 'used' })}>
                      {label}<Arrow className={cn('size-3', !active && 'invisible')} aria-hidden />
                    </button>
                  </th>
                )
              })}
            </tr>
          </thead>
          <tbody>
            {rows.map(({ node, used }) => (
              <tr key={node.id} className="hover:bg-accent/50 cursor-pointer border-b" onClick={() => go({ name: 'node', id: node.id })}>
                <td className="py-2 pr-3 pl-6">
                  <button className="focus-visible:ring-ring/50 rounded text-left outline-none focus-visible:ring-2">{node.title}</button>
                </td>
                <td className="text-muted-foreground px-3 py-2">{node.fields.category}</td>
                <td className="px-3 py-2">{node.fields.reliability && <Reliability level={node.fields.reliability} />}</td>
                <td className="text-muted-foreground py-2 pr-6 pl-3 tabular-nums">{used}件</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Page>
  )
}
