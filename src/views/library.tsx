import { ArrowDownIcon, ArrowUpIcon } from 'lucide-react'
import { useMemo, useState } from 'react'
import { KindIcon, Page, Reliability } from '@/components/parts'
import { Button } from '@/components/ui/button'
import type { Node } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { cn } from '@/lib/utils'

/** 並べる種類と、その列。used は、そのノードを使っている数 */
const LISTS = {
  情報源: {
    user: '根拠', empty: '情報源はまだありません。チャットで資料を探すと、ここに並びます。',
    columns: [{ key: 'title', label: '名前' }, { key: 'category', label: '分類' }, { key: 'reliability', label: '信頼度' }, { key: 'used', label: '使っている根拠' }],
  },
  発言者: {
    user: '意見', empty: '発言者はまだありません。争点への意見を探すと、ここに並びます。',
    columns: [{ key: 'title', label: '名前' }, { key: 'type', label: '種別' }, { key: 'used', label: '意見' }],
  },
} as const
type Kind = keyof typeof LISTS
type Key = (typeof LISTS)[Kind]['columns'][number]['key']

/** 情報源と発言者を、階層なしで並べる */
export function LibraryView() {
  const { graph, go } = useUi()
  const [kind, setKind] = useState<Kind>(() => (localStorage.getItem('library') === '発言者' ? '発言者' : '情報源'))
  const { user, empty, columns } = LISTS[kind]
  const [sort, setSort] = useState<{ key: Key; down: boolean }>({ key: 'title', down: false })
  const rows = useMemo(() => {
    const used = (n: Node) => graph.from(n.id, user).length
    const text = (n: Node) => (sort.key === 'title' ? n.title : (n.fields[sort.key] ?? ''))
    const compare = (a: Node, b: Node) => {
      if (sort.key === 'used') return used(a) - used(b)
      // 書いていないものは、向きに関係なく最後に置く
      if (!text(a) !== !text(b)) return (text(a) ? -1 : 1) * (sort.down ? -1 : 1)
      return text(a).localeCompare(text(b), 'ja')
    }
    return graph.nodes.filter((n) => n.kind === kind)
      .sort((a, b) => compare(a, b) * (sort.down ? -1 : 1) || a.title.localeCompare(b.title, 'ja'))
      .map((node) => ({ node, used: used(node) }))
  }, [graph, sort, kind, user])

  return (
    <Page title="ライブラリ">
      <div className="flex gap-1 px-6 pt-1" role="group" aria-label="並べるもの">
        {(Object.keys(LISTS) as Kind[]).map((k) => (
          <Button key={k} size="sm" variant={k === kind ? 'secondary' : 'ghost'} aria-pressed={k === kind}
            onClick={() => { setKind(k); setSort({ key: 'title', down: false }); localStorage.setItem('library', k) }}>
            {k}<span className="text-muted-foreground tabular-nums">{graph.nodes.filter((n) => n.kind === k).length}</span>
          </Button>
        ))}
      </div>
      {!rows.length ? <p className="text-muted-foreground px-6 pt-4 leading-7">{empty}</p> : (
        <table className="mt-3 mb-6 w-full">
          <thead>
            <tr>
              {columns.map(({ key, label }) => {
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
                {columns.map(({ key }) => (
                  <td key={key} className="text-muted-foreground px-3 py-2 tabular-nums first:pl-6 last:pr-6">
                    {key === 'title' ? <button className="text-foreground focus-visible:ring-ring/50 flex items-center gap-2 rounded text-left outline-none focus-visible:ring-2">{kind === '発言者' && <KindIcon node={node} />}{node.title}</button>
                      : key === 'reliability' ? node.fields.reliability && <Reliability level={node.fields.reliability} />
                      : key === 'used' ? `${used}件` : node.fields[key]}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Page>
  )
}
