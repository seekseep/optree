import { ArrowUpIcon, SquareIcon, XIcon } from 'lucide-react'
import { useContext, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import type { Node } from '@/lib/api'
import { nameOf } from '@/lib/graph'
import { UiContext } from '@/lib/ui'
import { cn } from '@/lib/utils'
import { hint, KindIcon } from './parts'
import { PlaceHelp } from './place-help'
import { Places, usePlaces } from './places'

/** カーソルの直前に書きかけの「@言葉」 */
const WRITING = /[@@]([^\s@@]*)$/

/** チャットの入力欄。いま話しているノードを「@題名」で示し、「@」を打つとほかのノードも選べる */
export function Composer({ draft, setDraft, phase, about, asksPlace, onDetach, onSend, onStop }: {
  draft: string
  setDraft: (text: string) => void
  phase: 'idle' | 'starting' | 'ready' | 'working'
  about: Node | null
  /** 住民票のある場所を聞かれているか。市区町村の候補を出す */
  asksPlace: boolean
  onDetach: () => void
  onSend: () => void
  onStop: () => void
}) {
  const ui = useContext(UiContext)
  const input = useRef<HTMLTextAreaElement>(null)
  const [writing, setWriting] = useState<string | null>(null)
  const [at, setAt] = useState(0)
  const busy = phase === 'working' || phase === 'starting'
  const found = useMemo(() => (writing === null ? [] : (ui?.graph.named(writing) ?? [])), [ui?.graph, writing])

  const places = usePlaces(asksPlace && !found.length ? draft : '', setDraft)

  const look = () => {
    const { value, selectionStart } = input.current!
    setWriting(value.slice(0, selectionStart).match(WRITING)?.[1] ?? null)
    setAt(0)
  }
  const pick = (node: Node) => {
    const box = input.current!
    const before = box.value.slice(0, box.selectionStart).replace(WRITING, `@${nameOf(node)} `)
    setDraft(before + box.value.slice(box.selectionStart))
    setWriting(null)
    requestAnimationFrame(() => { box.focus(); box.setSelectionRange(before.length, before.length) })
  }
  const onKeyDown = (event: KeyboardEvent) => {
    // 日本語の変換を確定するEnterでは送らない(SafariはkeyCode 229で分かる)
    if (event.nativeEvent.isComposing || event.keyCode === 229) return
    if (found.length) {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
      if (step) setAt((at + step + found.length) % found.length)
      else if (event.key === 'Enter' || event.key === 'Tab') pick(found[at])
      else if (event.key === 'Escape') setWriting(null)
      else return
      return event.preventDefault()
    }
    if (places.onKey(event)) return
    if (event.key !== 'Enter' || event.shiftKey) return
    event.preventDefault()
    if (!busy && draft.trim()) onSend()
  }

  return (
    <div className="relative border-t p-3">
      {found.length > 0 && (
        <ul id="mentions" role="listbox" aria-label="ノードを選ぶ" className="bg-popover absolute inset-x-3 bottom-full z-10 mb-1 max-h-72 overflow-auto rounded-lg border p-1 shadow-md">
          {found.map((n, i) => (
            <li key={n.id} id={`mention-${n.id}`} role="option" aria-selected={i === at} className={cn('flex cursor-default items-start gap-2 rounded-md px-2 py-1.5', i === at && 'bg-accent')}
              onMouseMove={() => setAt(i)} onMouseDown={(e) => { e.preventDefault(); pick(n) }}>
              <KindIcon node={n} className="mt-0.5 size-4" />
              <span className="min-w-0 flex-1"><span className="block truncate">{nameOf(n)}</span><span className="text-muted-foreground block truncate text-xs">{[n.kind, ui && hint(ui.graph, n)].filter(Boolean).join('・')}</span></span>
            </li>
          ))}
        </ul>
      )}
      <Places places={places} className="inset-x-3 bottom-full mb-1" />
      {/* 原本のページは画面の手前に重なり、説明が隠れるので出さない */}
      {asksPlace && ui?.view.name !== 'original' && <div className="mb-1"><PlaceHelp label="住民票のある場所を入れる理由" /></div>}
      <div className="border-input focus-within:border-ring focus-within:ring-ring/50 dark:bg-input/30 rounded-md border shadow-xs transition-[color,box-shadow] focus-within:ring-[3px]">
        {about && (
          <div className="flex px-2 pt-2">
            <span className="bg-primary/10 text-primary flex max-w-full items-center rounded px-1.5 py-0.5 text-xs" title={`${about.kind} ${about.id}。この話として送ります`}>
              <span className="truncate">@{nameOf(about)}</span>
              <button className="hover:bg-primary/15 focus-visible:ring-ring/50 -mr-0.5 ml-1 rounded p-0.5 outline-none focus-visible:ring-2" aria-label={`${nameOf(about)}を外す`} onClick={onDetach}><XIcon className="size-3" /></button>
            </span>
          </div>
        )}
        <div className="relative">
          <Textarea ref={input} aria-label="チャットに書く" placeholder={ui ? '聞きたいこと、したいことを書く' : '答えを書く'} rows={3}
            aria-autocomplete="list" aria-controls={found.length ? 'mentions' : places.aria['aria-controls']} aria-activedescendant={found.length ? `mention-${found[at].id}` : places.aria['aria-activedescendant']}
            className="max-h-60 resize-none border-0 bg-transparent pr-12 shadow-none focus-visible:ring-0 dark:bg-transparent"
            value={draft} onChange={(e) => { setDraft(e.target.value); look() }} onKeyDown={onKeyDown} onClick={look} onBlur={() => { setWriting(null); places.close() }} />
          {phase === 'working'
            ? <Button size="icon-sm" className="absolute right-2 bottom-2" aria-label="止める" onClick={onStop}><SquareIcon /></Button>
            : <Button size="icon-sm" className="absolute right-2 bottom-2" aria-label="送る" disabled={busy || !draft.trim()} onClick={onSend}><ArrowUpIcon /></Button>}
        </div>
      </div>
    </div>
  )
}
