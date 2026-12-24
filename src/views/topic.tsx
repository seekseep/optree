import { PlusIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { AddItem, AddPosition } from '@/components/forms'
import { Markdown } from '@/components/markdown'
import { Page } from '@/components/parts'
import { OpinionTree } from '@/components/tree'
import { Button } from '@/components/ui/button'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Textarea } from '@/components/ui/textarea'
import { api, type Topic } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { ItemTable } from './data'
import { OpinionView } from './opinion'

const NAMES: Record<string, string> = {
  'README.md': '概要',
  'positions.md': '立場',
  'facts-and-feelings.md': '事実と感情',
  'history-and-culture.md': '歴史と文化',
  'numbers.md': '数値',
  'foreign-cases.md': '外国の事例',
}

function Doc({ path }: { path: string }) {
  const { snapshot, reload } = useUi()
  const [text, setText] = useState<string | null>(null)
  const [draft, setDraft] = useState<string | null>(null)
  // ファイルが外で変わったら読み直す。編集中の文面には触らない
  useEffect(() => {
    let live = true
    api.readDoc(path).then((t) => live && setText(t), (e) => live && toast.error(String(e)))
    return () => { live = false }
  }, [path, snapshot])
  const [base, setBase] = useState('')
  if (text === null) return null
  if (draft === null) {
    return (
      <div className="relative max-w-4xl px-6 py-5">
        <Button size="sm" variant="outline" className="absolute top-5 right-6" onClick={() => { setBase(text); setDraft(text) }}>編集</Button>
        <Markdown text={text} className="pr-20" />
      </div>
    )
  }
  const save = async () => {
    try {
      await api.writeDoc(path, base, draft)
      setDraft(null)
      await reload()
    } catch (e) {
      toast.error(String(e))
    }
  }
  return (
    <div className="flex h-full flex-col gap-3 px-6 py-4">
      <Textarea aria-label="文書の中身" className="flex-1 resize-none font-mono leading-6" value={draft} onChange={(e) => setDraft(e.target.value)} />
      <div className="flex justify-end gap-2">
        <Button size="sm" variant="ghost" onClick={() => setDraft(null)}>やめる</Button>
        <Button size="sm" onClick={save}>保存する</Button>
      </div>
    </div>
  )
}

export function TopicView({ topic, tab = 'tree' }: { topic: Topic; tab?: string }) {
  const { snapshot, go } = useUi()
  const items = snapshot.items.filter((i) => i.topic === topic.id)
  const files = [...Object.keys(NAMES).filter((f) => topic.files.includes(f)), ...topic.files.filter((f) => !(f in NAMES))]
  return (
    <Page
      title={topic.title}
      lead={`次の動き: ${topic.next || '未調査'}`}
      actions={<>
        <AddPosition topic={topic.id} trigger={<Button size="sm" variant="outline"><PlusIcon />立場を加える</Button>} />
        <AddItem topic={topic.id} trigger={<Button size="sm" variant="outline"><PlusIcon />データを加える</Button>} />
      </>}
    >
      <div className="flex h-full flex-col">
        <Tabs value={tab} onValueChange={(t) => go({ name: 'topic', id: topic.id, tab: t })} className="border-b px-4">
          <TabsList variant="line" className="h-10">
            <TabsTrigger value="tree">意見の木</TabsTrigger>
            <TabsTrigger value="opinion">自分の意見</TabsTrigger>
            <TabsTrigger value="data">データ {items.length}</TabsTrigger>
            {files.map((f) => <TabsTrigger key={f} value={f}>{NAMES[f] ?? f}</TabsTrigger>)}
          </TabsList>
        </Tabs>
        <div className="min-h-0 flex-1 overflow-auto">
          {tab === 'tree' ? <OpinionTree topic={topic} />
            : tab === 'opinion' ? <OpinionView key={topic.id} topic={topic} />
            : tab === 'data' ? <ItemTable items={items} />
            : <Doc key={tab} path={`${topic.dir}/${tab}`} />}
        </div>
      </div>
    </Page>
  )
}
