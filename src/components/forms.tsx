import { useState, type FormEvent, type ReactNode } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { api, KINDS, RELIABILITIES, RELIABILITY_HELP } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { Choice, Field } from './parts'

const options = (values: readonly string[]) => values.map((v) => ({ value: v, label: v }))
const levels = RELIABILITIES.map((r) => ({ value: r, label: `${r}: ${RELIABILITY_HELP[r]}` }))
export const splitRefs = (text: string) => [...new Set(text.toUpperCase().match(/D\d{2,}/g) ?? [])]

function FormDialog({ title, lead, trigger, submit, children }: {
  title: string; lead?: string; trigger: ReactNode; submit: () => Promise<void>; children: ReactNode
}) {
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const { reload } = useUi()
  const onSubmit = async (event: FormEvent) => {
    event.preventDefault()
    setBusy(true)
    try {
      await submit()
      setOpen(false)
      await reload()
    } catch (error) {
      toast.error(String(error))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>{trigger}</DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-2xl">
        <form onSubmit={onSubmit} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            <DialogDescription>{lead}</DialogDescription>
          </DialogHeader>
          {children}
          <DialogFooter><Button type="submit" disabled={busy}>追加する</Button></DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

export function AddItem({ topic, trigger }: { topic?: string; trigger: ReactNode }) {
  const { snapshot, go } = useUi()
  const empty = { topic: topic ?? '', kind: '事実', reliability: 'A', source: '', title: '', body: '', date: '', url: '', note: '' }
  const [form, setForm] = useState(empty)
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch })
  const submit = async () => {
    const id = await api.addItem(form)
    setForm(empty)
    toast.success(`${id} を追加しました`)
    go({ name: 'data', id })
  }
  return (
    <FormDialog title="データを加える" lead="原本で確かめた内容を1件ずつ書きます。" trigger={trigger} submit={submit}>
      <div className="grid grid-cols-2 gap-4">
        <Field label="トピック"><Choice label="トピックを選ぶ" value={form.topic} onChange={(v) => set({ topic: v ?? '' })}
          options={snapshot.topics.map((t) => ({ value: t.id, label: `${t.id} ${t.title}` }))} /></Field>
        <Field label="情報源"><Choice label="情報源を選ぶ" value={form.source} onChange={(v) => set({ source: v ?? '' })}
          options={snapshot.sources.map((s) => ({ value: s.id, label: `${s.id} ${s.name}` }))} /></Field>
        <Field label="種類"><Choice label="種類" value={form.kind} onChange={(v) => set({ kind: v ?? '' })} options={options(KINDS)} /></Field>
        <Field label="信頼度"><Choice label="信頼度" value={form.reliability} onChange={(v) => set({ reliability: v ?? '' })} options={levels} /></Field>
      </div>
      <Field label="題名"><Input required value={form.title} onChange={(e) => set({ title: e.target.value })} /></Field>
      <div className="grid grid-cols-[1fr_10rem] gap-4">
        <Field label="原本のURL"><Input type="url" value={form.url} onChange={(e) => set({ url: e.target.value })} /></Field>
        <Field label="発表や出来事の日"><Input value={form.date} placeholder="2026-12-24" onChange={(e) => set({ date: e.target.value })} /></Field>
      </div>
      <Field label="内容"><Textarea required rows={6} value={form.body} onChange={(e) => set({ body: e.target.value })} /></Field>
      <Field label="読むときの注意"><Input value={form.note} onChange={(e) => set({ note: e.target.value })} /></Field>
    </FormDialog>
  )
}

export function AddTopic({ trigger }: { trigger: ReactNode }) {
  const { go } = useUi()
  const empty = { title: '', slug: '', priority: '中', next: '', reason: '' }
  const [form, setForm] = useState(empty)
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch })
  const submit = async () => {
    const id = await api.addTopic(form)
    setForm(empty)
    go({ name: 'topic', id })
  }
  return (
    <FormDialog title="トピックを加える" lead="一つのことから、枝葉を広げていきます。" trigger={trigger} submit={submit}>
      <Field label="題名"><Input required value={form.title} onChange={(e) => set({ title: e.target.value })} /></Field>
      <div className="grid grid-cols-2 gap-4">
        <Field label="フォルダ名" hint="英小文字、数字、ハイフン">
          <Input required pattern="[a-z0-9][a-z0-9\-]*" value={form.slug} onChange={(e) => set({ slug: e.target.value })} /></Field>
        <Field label="優先度"><Choice label="優先度" value={form.priority} onChange={(v) => set({ priority: v ?? '' })} options={options(['高', '中', '低'])} /></Field>
      </div>
      <Field label="自分に関わる理由"><Input value={form.reason} onChange={(e) => set({ reason: e.target.value })} /></Field>
      <Field label="次の動き"><Input value={form.next} placeholder="例: 2027年の通常国会" onChange={(e) => set({ next: e.target.value })} /></Field>
    </FormDialog>
  )
}

export function AddPosition({ topic, trigger }: { topic: string; trigger: ReactNode }) {
  const empty = { holder: '', stance: '', reason: '', refs: '' }
  const [form, setForm] = useState(empty)
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch })
  const submit = async () => {
    await api.addPosition({ ...form, topic, refs: splitRefs(form.refs) })
    setForm(empty)
  }
  return (
    <FormDialog title="立場を加える" lead="本人や団体の発表で確かめた立場だけを加えます。" trigger={trigger} submit={submit}>
      <Field label="だれの立場か"><Input required value={form.holder} onChange={(e) => set({ holder: e.target.value })} /></Field>
      <Field label="考え方" hint="同じ言葉で書いた立場は、1つの枝にまとまります"><Input required value={form.stance} onChange={(e) => set({ stance: e.target.value })} /></Field>
      <Field label="主な理由"><Textarea value={form.reason} onChange={(e) => set({ reason: e.target.value })} /></Field>
      <Field label="根拠のデータ"><Input required value={form.refs} placeholder="D001 D002" onChange={(e) => set({ refs: e.target.value })} /></Field>
    </FormDialog>
  )
}

export function AddSource({ trigger }: { trigger: ReactNode }) {
  const { snapshot } = useUi()
  const empty = { name: '', url: '', provides: '', reliability: 'A', category: '' }
  const [form, setForm] = useState(empty)
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch })
  const submit = async () => {
    toast.success(`${await api.addSource(form)} を追加しました`)
    setForm(empty)
  }
  return (
    <FormDialog title="情報源を加える" trigger={trigger} submit={submit}>
      <Field label="名前"><Input required value={form.name} onChange={(e) => set({ name: e.target.value })} /></Field>
      <Field label="URL"><Input required type="url" value={form.url} onChange={(e) => set({ url: e.target.value })} /></Field>
      <Field label="取れるデータ"><Input value={form.provides} onChange={(e) => set({ provides: e.target.value })} /></Field>
      <div className="grid grid-cols-2 gap-4">
        <Field label="分類"><Input required list="categories" value={form.category} onChange={(e) => set({ category: e.target.value })} /></Field>
        <Field label="基本の信頼度"><Choice label="信頼度" value={form.reliability} onChange={(v) => set({ reliability: v ?? '' })} options={levels} /></Field>
      </div>
      <datalist id="categories">{[...new Set(snapshot.sources.map((s) => s.category))].map((c) => <option key={c} value={c} />)}</datalist>
    </FormDialog>
  )
}
