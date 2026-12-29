import { openUrl } from '@tauri-apps/plugin-opener'
import { ExternalLinkIcon, SearchIcon } from 'lucide-react'
import { useState } from 'react'
import { Page } from '@/components/parts'
import { Button } from '@/components/ui/button'
import type { Candidate } from '@/lib/api'
import { useUi } from '@/lib/ui'

function Card({ item }: { item: Candidate }) {
  const { graph, go, send } = useUi()
  const topic = graph.topics().find((t) => t.title === item.title)
  const meta = [item.place, item.stage, item.date && `次は${item.date}`].filter(Boolean).join('・')
  return (
    <li className="bg-card rounded-lg border p-4">
      <p className="text-muted-foreground text-xs">{meta}</p>
      <h3 className="mt-1 text-base font-semibold">{item.title}</h3>
      <p className="mt-1 leading-6">{item.decides}</p>
      {item.reason && <p className="text-muted-foreground mt-2 leading-6">{item.reason}</p>}
      {item.official && item.official !== item.title && <p className="text-muted-foreground mt-2 text-xs wrap-anywhere">元の題名: {item.official}</p>}
      <div className="mt-3 flex flex-wrap gap-2">
        {topic
          ? <Button size="sm" variant="outline" onClick={() => go({ name: 'tree', id: topic.id })}>ツリーを開く</Button>
          : <Button size="sm" onClick={() => send(`「${item.title}」をトピックにして、争点を洗い出したいです。`)}>これを選ぶ</Button>}
        <Button size="sm" variant="ghost" className="text-muted-foreground" onClick={() => openUrl(item.url)}><ExternalLinkIcon />元のページを見る</Button>
      </div>
    </li>
  )
}

/** トピックの候補。次の日付が近い順に並び、新たに探すと足される */
export function CandidatesView() {
  const { snapshot: { candidates }, send } = useUi()
  const picked = candidates.filter((c) => c.picked)
  const [all, setAll] = useState(false)
  const shown = all || !picked.length ? candidates : picked
  return (
    <Page title="トピック">
      <div className="max-w-3xl px-6 pt-1 pb-6">
        <p className="text-muted-foreground leading-6">いま決まろうとしていることの中から、気になるものを選びます。</p>
        <Button size="sm" variant="outline" className="mt-3" onClick={() => send(candidates.length ? 'いまある候補のほかに、新たにトピックの候補を探してください。' : 'トピックの候補を探してください。')}><SearchIcon />新たに探す</Button>
        <h2 className="mt-6 font-semibold">候補 {candidates.length > 0 && candidates.length}</h2>
        <p className="text-muted-foreground mt-1 text-xs">{candidates.length ? '次の日付が近い順です。' : 'まだありません。「新たに探す」を押すと、Claudeが探して、ここに並べます。'}</p>
        <ul className="mt-3 grid gap-3">{shown.map((c) => <Card key={c.title + c.url} item={c} />)}</ul>
        {picked.length > 0 && picked.length < candidates.length && (
          <Button size="sm" variant="outline" className="mt-4" onClick={() => setAll(!all)}>{all ? '絞ったものだけ見る' : `すべて見る(${candidates.length}件)`}</Button>
        )}
      </div>
    </Page>
  )
}
