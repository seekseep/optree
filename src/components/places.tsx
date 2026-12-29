import { useEffect, useId, useMemo, useRef, useState, type ComponentProps, type KeyboardEvent } from 'react'
import { Input } from '@/components/ui/input'
import { findPlaces } from '@/lib/places'
import { cn } from '@/lib/utils'

/** 書きかけの文字に合う市区町村の候補と、キーでの選び方 */
export function usePlaces(text: string, onPick: (name: string) => void) {
  const id = useId()
  const [closed, setClosed] = useState(false)
  const [at, setAt] = useState(0)
  const all = useMemo(() => findPlaces(text), [text])
  useEffect(() => { setClosed(false); setAt(0) }, [text])
  const found = closed ? [] : all
  const onKey = (event: KeyboardEvent) => {
    // 日本語の変換を確定するEnterでは選ばない(SafariはkeyCode 229で分かる)
    if (!found.length || event.nativeEvent.isComposing || event.keyCode === 229) return false
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
    if (step) setAt((at + step + found.length) % found.length)
    else if (event.key === 'Enter') onPick(found[at].name)
    else if (event.key === 'Escape') setClosed(true)
    else return false
    event.preventDefault()
    return true
  }
  const aria = found.length ? { 'aria-controls': id, 'aria-activedescendant': `${id}-${at}` } : {}
  return { id, found, at, setAt, onPick, onKey, close: () => setClosed(true), aria }
}

export function Places({ places: { id, found, at, setAt, onPick }, className }: { places: ReturnType<typeof usePlaces>; className?: string }) {
  const current = useRef<HTMLLIElement>(null)
  useEffect(() => { current.current?.scrollIntoView({ block: 'nearest' }) }, [at])
  if (!found.length) return null
  return (
    <ul id={id} role="listbox" aria-label="市区町村を選ぶ" className={cn('bg-popover absolute z-10 max-h-64 overflow-auto rounded-lg border p-1 shadow-md', className)}>
      {found.map((p, i) => (
        <li key={p.name} ref={i === at ? current : undefined} id={`${id}-${i}`} role="option" aria-selected={i === at} className={cn('flex cursor-default items-baseline gap-2 rounded-md px-2 py-1.5', i === at && 'bg-accent')}
          onMouseMove={() => setAt(i)} onMouseDown={(e) => { e.preventDefault(); onPick(p.name) }}>
          {p.city}<span className="text-muted-foreground text-xs">{p.pref}</span>
        </li>
      ))}
    </ul>
  )
}

/** 市区町村の候補が出る入力欄。候補に無い書き方もできる */
export function PlaceInput({ value, onValue, ...props }: Omit<ComponentProps<typeof Input>, 'value'> & { value: string; onValue: (value: string) => void }) {
  // 開いただけでは出さず、書き始めたら出す
  const [typed, setTyped] = useState(false)
  const places = usePlaces(typed ? value : '', onValue)
  return (
    <div className="relative">
      <Input {...props} role="combobox" aria-autocomplete="list" aria-expanded={places.found.length > 0} {...places.aria} value={value}
        onChange={(e) => { setTyped(true); onValue(e.target.value) }} onKeyDown={places.onKey} onBlur={() => setTyped(false)} />
      <Places places={places} className="inset-x-0 top-full mt-1" />
    </div>
  )
}
