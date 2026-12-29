import { SparklesIcon, Trash2Icon } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import type { Capture, Highlight } from '@/lib/api'

/** ハイライトした文。色だけに頼らず、種類を言葉でも示す */
export function Quote({ highlight: h, note = true, short = false }: { highlight: Highlight; note?: boolean; short?: boolean }) {
  return (
    <div className="border-l-4 pl-3 leading-6" style={{ borderColor: `var(--mark-${h.kind === '注意' ? 'care' : 'keep'})` }}>
      <p className="text-muted-foreground text-xs">{h.kind}{h.by === 'Claude' && `・Claudeが見つけた${h.candidate ? '候補' : '点'}`}</p>
      <p className="mt-0.5">{short && h.quote.length > 90 ? `${h.quote.slice(0, 90)}…` : h.quote}</p>
      {note && h.note && <p className="text-muted-foreground mt-1 whitespace-pre-wrap">{h.note}</p>}
    </div>
  )
}

function Note({ value, onSave }: { value: string; onSave: (note: string) => void }) {
  const [text, setText] = useState(value)
  return (
    <Textarea aria-label="メモ" placeholder="メモ" rows={1} className="mt-2 min-h-8 resize-none py-1.5" value={text}
      onChange={(e) => setText(e.target.value)} onBlur={() => { if (text.trim() !== value) onSave(text) }} />
  )
}

export function HighlightList({ highlights, captures, missing, busy, onReveal, onKeep, onNote, onRemove, onAsk, onOpen, onSave }: {
  highlights: Highlight[]
  captures: Capture[]
  /** 開いているページに見つからないハイライトの番号 */
  missing: string[]
  busy: boolean
  onReveal: (h: Highlight) => void
  onKeep: (h: Highlight) => void
  onNote: (h: Highlight, note: string) => void
  onRemove: (h: Highlight) => void
  onAsk: () => void
  onOpen: (capture: Capture) => void
  onSave: () => void
}) {
  return (
    <div className="grid gap-5">
      {highlights.length === 0 && (
        <p className="text-muted-foreground leading-6">原本の文章をなぞって選び、上の「大事」か「注意」を押すと、色が付いてここに並びます。</p>
      )}
      <ul className="grid gap-4">
        {highlights.map((h) => (
          <li key={h.id}>
            <button className="hover:bg-muted/60 focus-visible:ring-ring/50 w-full rounded-r-md text-left outline-none focus-visible:ring-2" onClick={() => onReveal(h)}>
              <Quote highlight={h} note={h.candidate} short />
            </button>
            {missing.includes(h.id) && <p className="text-muted-foreground mt-1 text-xs leading-5">開いているページには見つかりません。押すとスナップショットで開きます。</p>}
            {h.candidate ? (
              <div className="mt-2 flex gap-2">
                <Button size="sm" variant="outline" onClick={() => onKeep(h)}>残す</Button>
                <Button size="sm" variant="ghost" onClick={() => onRemove(h)}>消す</Button>
              </div>
            ) : (
              <div className="flex items-end gap-1">
                <Note key={h.note} value={h.note} onSave={(note) => onNote(h, note)} />
                <Button size="icon-sm" variant="ghost" aria-label="ハイライトを消す" onClick={() => onRemove(h)}><Trash2Icon /></Button>
              </div>
            )}
          </li>
        ))}
      </ul>
      <Button variant="outline" disabled={busy} onClick={onAsk}><SparklesIcon />Claudeに注意点を探してもらう</Button>
      <section className="border-t pt-4">
        <div className="flex items-center justify-between">
          <h2 className="font-semibold">スナップショット</h2>
          <Button size="sm" variant="ghost" disabled={busy} onClick={onSave}>スナップショットを残す</Button>
        </div>
        <p className="text-muted-foreground mt-1 text-xs leading-5">ページが消えたり変わったりしても読める写し。ハイライトを付けると自動で残ります。</p>
        <ul className="mt-2 grid gap-1">
          {captures.toReversed().map((c) => (
            <li key={c.path}><button className="text-left underline-offset-4 hover:underline" title={c.url} onClick={() => onOpen(c)}>{c.date} の写し</button></li>
          ))}
        </ul>
      </section>
    </div>
  )
}
