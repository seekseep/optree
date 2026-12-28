import { convertFileSrc } from '@tauri-apps/api/core'
import { CheckIcon, EyeIcon, PlusIcon, SearchIcon } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'
import { AddItem } from '@/components/forms'
import { Quote } from '@/components/highlights'
import { Markdown } from '@/components/markdown'
import { Choice, Page, Reliability } from '@/components/parts'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { api, KINDS, RELIABILITIES, type Hit, type Item, type Query } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { cn } from '@/lib/utils'

const options = (values: readonly string[]) => values.map((v) => ({ value: v, label: v }))

export function ItemTable({ items, selected }: { items: Item[]; selected?: string }) {
  const { go } = useUi()
  if (!items.length) return <p className="text-muted-foreground p-6">あてはまるデータはありません。</p>
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button
            className={cn('hover:bg-muted/60 focus-visible:ring-ring/50 block w-full border-b px-6 py-2.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset', selected === item.id && 'bg-accent')}
            aria-current={selected === item.id || undefined}
            onClick={() => go({ name: 'data', id: item.id })}
          >
            <span className="flex items-baseline gap-2">
              <span className="text-muted-foreground font-mono text-xs">{item.id}</span>
              <span className="flex-1 font-medium">{item.title}</span>
              {item.checked && <CheckIcon className="text-primary size-4 self-center" aria-label="原本を確かめた" />}
            </span>
            <span className="text-muted-foreground mt-0.5 block text-xs">{item.kind}・信頼度{item.reliability}・{item.date || '日付なし'}</span>
          </button>
        </li>
      ))}
    </ul>
  )
}

export function ItemFacts({ item }: { item: Item }) {
  const { snapshot, go } = useUi()
  const source = snapshot.sources.find((s) => s.id === item.source)
  const topic = snapshot.topics.find((t) => t.id === item.topic)
  return (
    <dl className="grid grid-cols-[5rem_1fr] gap-x-3 gap-y-1.5">
      <dt className="text-muted-foreground">トピック</dt>
      <dd><button className="text-left underline-offset-4 hover:underline" onClick={() => go({ name: 'topic', id: item.topic })}>{topic?.title ?? item.topic}</button></dd>
      <dt className="text-muted-foreground">情報源</dt><dd>{source?.name ?? item.source}</dd>
      <dt className="text-muted-foreground">日付</dt><dd>{item.date || '不明'}</dd>
      <dt className="text-muted-foreground">取得</dt><dd>{item.retrieved || '不明'}</dd>
      <dt className="text-muted-foreground">原本</dt><dd>{item.checked ? `${item.checked} に自分で確かめた` : 'まだ自分で確かめていない'}</dd>
    </dl>
  )
}

function Detail({ item }: { item: Item }) {
  const { snapshot, go, reload } = useUi()
  const highlights = snapshot.highlights.filter((h) => h.item === item.id && !h.candidate)
  const update = async (patch: { kind?: string; reliability?: string }) => {
    try {
      await api.updateItem(item.id, patch)
      await reload()
    } catch (e) {
      toast.error(String(e))
    }
  }
  return (
    <article className="px-6 py-5">
      <div className="flex items-start justify-between gap-4">
        <h2 className="text-lg font-semibold">{item.title}</h2>
        {item.url && <Button size="sm" onClick={() => go({ name: 'original', id: item.id })}><EyeIcon />原本を見る</Button>}
      </div>
      <div className="mt-3 flex items-center gap-2">
        <Badge variant="secondary" className="font-mono">{item.id}</Badge>
        <Choice label="種類" value={item.kind} onChange={(kind) => update({ kind })} options={options(KINDS)} />
        <Choice label="信頼度" value={item.reliability} onChange={(reliability) => update({ reliability })}
          options={RELIABILITIES.map((r) => ({ value: r, label: `信頼度${r}` }))} />
        <Reliability level={item.reliability} />
      </div>
      <div className="mt-5"><ItemFacts item={item} /></div>
      <Markdown text={item.body} className="mt-6" />
      {highlights.length > 0 && (
        <section className="mt-6">
          <h3 className="font-semibold">ハイライト</h3>
          <ul className="mt-2 grid gap-3">
            {highlights.map((h) => <li key={h.id}><Quote highlight={h} /></li>)}
          </ul>
        </section>
      )}
      {item.screenshot && (
        <figure className="mt-6">
          <img className="max-h-[32rem] rounded-lg border object-contain object-left-top" alt={`${item.title} の画面`} src={convertFileSrc(`${snapshot.root}/${item.screenshot}`)} />
          <figcaption className="text-muted-foreground mt-1.5 text-xs">{item.screenshot.split('/').at(-1)}</figcaption>
        </figure>
      )}
    </article>
  )
}

export function DataView({ id }: { id?: string }) {
  const { snapshot, go } = useUi()
  const [query, setQuery] = useState<Query>({ text: '' })
  const [hits, setHits] = useState<Hit[] | null>(null)
  const set = (patch: Partial<Query>) => setQuery({ ...query, ...patch })
  useEffect(() => {
    let live = true
    const timer = setTimeout(() => {
      api.search(query).then((h) => live && setHits(h), (e) => live && toast.error(String(e)))
    }, 120)
    return () => { live = false; clearTimeout(timer) }
  }, [query, snapshot])

  const items = useMemo(() => {
    const byId = new Map(snapshot.items.map((i) => [i.id, i]))
    return hits?.flatMap((h) => (h.target === 'data' ? (byId.get(h.id) ?? []) : [])) ?? []
  }, [hits, snapshot])
  const others = query.text.trim() ? (hits ?? []).filter((h) => h.target !== 'data') : []
  const item = snapshot.items.find((i) => i.id === id)

  return (
    <Page
      title="データ"
      lead={`${items.length}件`}
      actions={<AddItem trigger={<Button size="sm" variant="outline"><PlusIcon />データを加える</Button>} />}
    >
      <div className="flex h-full flex-col">
        <div className="flex flex-wrap items-center gap-2 border-b px-6 py-3">
          <div className="relative w-72">
            <SearchIcon className="text-muted-foreground absolute top-2 left-2.5 size-4" />
            <Input type="search" aria-label="検索" placeholder="言葉で探す" className="h-8 pl-8" value={query.text} onChange={(e) => set({ text: e.target.value })} />
          </div>
          <Choice label="トピック" all="すべてのトピック" className="max-w-56" value={query.topic} onChange={(topic) => set({ topic })}
            options={snapshot.topics.map((t) => ({ value: t.id, label: t.title }))} />
          <Choice label="種類" all="すべての種類" value={query.kind} onChange={(kind) => set({ kind })} options={options(KINDS)} />
          <Choice label="信頼度" all="すべての信頼度" value={query.reliability} onChange={(reliability) => set({ reliability })}
            options={RELIABILITIES.map((r) => ({ value: r, label: `信頼度${r}` }))} />
        </div>
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(18rem,2fr)_3fr]">
          <div className="overflow-auto border-r">
            {hits && <ItemTable items={items} selected={id} />}
            {others.length > 0 && (
              <section className="py-4">
                <h2 className="text-muted-foreground px-6 text-xs font-medium">文書、意見、情報源</h2>
                <ul className="mt-1">
                  {others.map((h) => (
                    <li key={h.target + h.id + h.file}>
                      <button className="hover:bg-muted/60 w-full px-6 py-1.5 text-left" onClick={() =>
                        h.target === 'source' ? go({ name: 'sources' }) : go({ name: 'topic', id: h.id, tab: h.target === 'opinion' ? 'opinion' : h.file })}>
                        {h.title}<span className="text-muted-foreground ml-2 text-xs">{h.target === 'opinion' ? '自分の意見' : h.file || h.id}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </div>
          <div className="overflow-auto">
            {item ? <Detail key={item.id} item={item} /> : <p className="text-muted-foreground p-6">左の一覧から選ぶと、内容と原本を見られます。</p>}
          </div>
        </div>
      </div>
    </Page>
  )
}
