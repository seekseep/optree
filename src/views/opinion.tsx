import { MessageCircleQuestionIcon } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { splitRefs } from '@/components/forms'
import { DataRef, Field } from '@/components/parts'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { api, type Opinion, type Topic } from '@/lib/api'
import { useUi } from '@/lib/ui'

function Past({ opinion }: { opinion: Opinion }) {
  const rows = [['理由', opinion.reason], ['迷っていること', opinion.doubt], ['前回から変わったこと', opinion.change]].filter(([, t]) => t)
  return (
    <li className="relative border-l pb-8 pl-6 last:pb-0">
      <span className="bg-primary absolute top-1.5 -left-[5px] size-[9px] rounded-full" aria-hidden />
      <time className="text-muted-foreground tabular-nums">{opinion.date}</time>
      <p className="mt-1 text-base leading-7 font-medium whitespace-pre-wrap">{opinion.view}</p>
      <dl className="mt-2 grid gap-2">
        {rows.map(([name, text]) => (
          <div key={name}><dt className="text-muted-foreground text-xs">{name}</dt><dd className="leading-6 whitespace-pre-wrap">{text}</dd></div>
        ))}
      </dl>
      {opinion.refs.length > 0 && <div className="mt-2 flex flex-wrap gap-1">{opinion.refs.map((r) => <DataRef key={r} id={r} />)}</div>}
    </li>
  )
}

/** 続けて見直せるように、1か月後を初めの値にする。空にもできる */
function nextMonth() {
  const day = new Date()
  day.setDate(day.getDate() + 30)
  return day.toLocaleDateString('sv-SE')
}

/** 自分の意見を書き、移り変わりを振り返る。前の版は消さない */
export function OpinionView({ topic }: { topic: Topic }) {
  const { snapshot, reload, ask } = useUi()
  const past = snapshot.opinions.filter((o) => o.topic === topic.id).reverse()
  const latest = past[0]
  const empty = { view: '', reason: '', doubt: '', change: '', refs: '', next_review: nextMonth() }
  const [form, setForm] = useState(empty)
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch })
  const refs = splitRefs(form.refs)
  const chosen = new Set(refs)
  const stances = topic.branches.filter((b) => b.confirmed)
  const unseen = stances.filter((b) => !b.refs.some((r) => chosen.has(r)))

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    try {
      await api.addOpinion({ ...form, refs, topic: topic.id })
      setForm(empty)
      toast.success('新しい版として保存しました')
      await reload()
    } catch (error) {
      toast.error(String(error))
    }
  }

  return (
    <div className="grid grid-cols-[minmax(22rem,1fr)_minmax(18rem,1fr)] gap-10 px-6 py-5">
      <form onSubmit={submit} className="grid content-start gap-4">
        <div className="flex items-center justify-between">
          <h2 className="font-semibold">{latest ? 'いまの考えを書き足す' : 'いまの考えを書く'}</h2>
          <Button type="button" size="sm" variant="ghost"
            onClick={() => ask(`${topic.id} ${topic.title} について、私の考えを整理したいです。違う立場の根拠も挙げながら、考えるための問いを出してください。`)}>
            <MessageCircleQuestionIcon />Claudeと考える
          </Button>
        </div>
        <Field label="考え"><Textarea required rows={4} value={form.view} onChange={(e) => set({ view: e.target.value })} /></Field>
        <Field label="理由"><Textarea rows={3} value={form.reason} onChange={(e) => set({ reason: e.target.value })} /></Field>
        <Field label="迷っていること"><Textarea rows={2} value={form.doubt} onChange={(e) => set({ doubt: e.target.value })} /></Field>
        {latest && <Field label="前回から変わったこと"><Textarea rows={2} value={form.change} onChange={(e) => set({ change: e.target.value })} /></Field>}
        <div className="grid grid-cols-[1fr_11rem] gap-4">
          <Field label="根拠のデータ"><Input value={form.refs} placeholder="D001 D002" onChange={(e) => set({ refs: e.target.value })} /></Field>
          <Field label="次に見直す日"><Input type="date" value={form.next_review} onChange={(e) => set({ next_review: e.target.value })} /></Field>
        </div>
        {unseen.length > 0 && (
          <div className="bg-muted/60 rounded-lg p-4">
            <p className="font-medium">根拠にまだ入っていない立場</p>
            <ul className="mt-2 grid gap-2">
              {unseen.map((b) => (
                <li key={b.stance} className="flex flex-wrap items-center gap-1">
                  <span className="mr-1">{b.stance}</span>
                  {b.refs.map((r) => <DataRef key={r} id={r} />)}
                </li>
              ))}
            </ul>
          </div>
        )}
        <div><Button type="submit">保存する</Button></div>
      </form>
      <section>
        <h2 className="mb-4 font-semibold">考えの移り変わり</h2>
        {past.length ? <ol>{past.map((o) => <Past key={o.file} opinion={o} />)}</ol>
          : <p className="text-muted-foreground">まだありません。書くたびに、前の考えを残したまま積み重なります。</p>}
      </section>
    </div>
  )
}
