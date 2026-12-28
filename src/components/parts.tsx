import type { ReactNode } from 'react'
import { Badge } from '@/components/ui/badge'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { RELIABILITIES, RELIABILITY_HELP, type Item } from '@/lib/api'
import { useUi } from '@/lib/ui'
import { CheckIcon } from 'lucide-react'

export function Reliability({ level }: { level: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild><Badge variant="outline" className="font-mono">{level}</Badge></TooltipTrigger>
      <TooltipContent>信頼度{level}: {RELIABILITY_HELP[level] ?? '未定義'}</TooltipContent>
    </Tooltip>
  )
}

/** データの番号。押すと開き、マウスを載せると題名が出る */
export function DataRef({ id }: { id: string }) {
  const { snapshot, go } = useUi()
  const item = snapshot.items.find((i) => i.id === id)
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          className="hover:bg-accent focus-visible:ring-ring/50 inline-flex items-center gap-0.5 rounded border px-1.5 py-0.5 font-mono text-xs outline-none focus-visible:ring-2"
          onClick={() => go({ name: 'data', id })}
        >
          {id}{item?.checked && <CheckIcon className="text-primary size-3" aria-label="原本を確かめた" />}
        </button>
      </TooltipTrigger>
      <TooltipContent className="max-w-xs">
        {item ? `${item.kind}・信頼度${item.reliability} ${item.title}` : 'データが見つかりません'}
      </TooltipContent>
    </Tooltip>
  )
}

/** 信頼度ごとの件数。帯だけに頼らず、数も書く */
export function ReliabilityBar({ items }: { items: Item[] }) {
  if (!items.length) return <span className="text-muted-foreground text-xs">なし</span>
  const counts = RELIABILITIES.map((r) => ({ r, n: items.filter((i) => i.reliability === r).length }))
  return (
    <div className="w-36">
      <div className="flex h-1.5 gap-0.5" aria-hidden>
        {counts.filter((c) => c.n).map(({ r, n }) => (
          <div key={r} className="rounded-xs" style={{ flexGrow: n, background: `var(--level-${r.toLowerCase()})` }} />
        ))}
      </div>
      <div className="text-muted-foreground mt-1 flex gap-2 text-xs tabular-nums">
        {counts.map(({ r, n }) => <span key={r}>{r} {n}</span>)}
      </div>
    </div>
  )
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <Label className="flex flex-col items-stretch gap-1.5 font-normal">
      <span className="font-medium">{label}</span>
      {children}
      {hint && <span className="text-muted-foreground text-xs leading-normal">{hint}</span>}
    </Label>
  )
}

const ALL = '__all__'

export function Choice({ value, onChange, options, all, label, className }: {
  value: string | undefined
  onChange: (value: string | undefined) => void
  options: { value: string; label: string }[]
  /** 「すべて」にあたる選択肢の名前。無ければ必ずどれかを選ぶ */
  all?: string
  label: string
  className?: string
}) {
  return (
    <Select value={value ?? (all ? ALL : '')} onValueChange={(v) => onChange(v === ALL ? undefined : v)}>
      <SelectTrigger size="sm" aria-label={label} className={className}><SelectValue placeholder={label} /></SelectTrigger>
      <SelectContent>
        {all && <SelectItem value={ALL}>{all}</SelectItem>}
        {options.map((o) => <SelectItem key={o.value} value={o.value}>{o.label}</SelectItem>)}
      </SelectContent>
    </Select>
  )
}

export function Page({ title, lead, actions, children }: { title: ReactNode; lead?: ReactNode; actions?: ReactNode; children: ReactNode }) {
  return (
    <div className="flex h-full min-w-0 flex-col">
      <header className="flex items-start justify-between gap-6 border-b px-6 py-4">
        <div className="min-w-0">
          <h1 className="text-lg font-semibold">{title}</h1>
          {lead && <p className="text-muted-foreground mt-0.5">{lead}</p>}
        </div>
        {actions && <div className="flex shrink-0 gap-2">{actions}</div>}
      </header>
      <div className="min-h-0 flex-1 overflow-auto">{children}</div>
    </div>
  )
}

/** まだ何も無い画面で、次にすることを1つだけ示す */
export function NextStep({ title, children, action }: { title: string; children: ReactNode; action: ReactNode }) {
  return (
    <section className="max-w-lg px-6 py-10">
      <h2 className="text-base font-semibold">{title}</h2>
      <p className="text-muted-foreground mt-2 mb-5 leading-7">{children}</p>
      {action}
    </section>
  )
}
