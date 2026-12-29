import { Building2Icon, CheckIcon, FileTextIcon, LibraryIcon, MessageCircleIcon, NotebookTextIcon, PencilLineIcon, SplitIcon, SproutIcon, UserIcon, UsersIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { Badge } from '@/components/ui/badge'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { RELIABILITY_HELP, type Node } from '@/lib/api'
import { countOf, isMine, nameOf, WHOLE, type Graph } from '@/lib/graph'
import { cn } from '@/lib/utils'
import { useUi } from '@/lib/ui'

const ICONS = { トピック: SproutIcon, 争点: SplitIcon, 意見: MessageCircleIcon, 発言者: UsersIcon, 根拠: FileTextIcon, 情報源: LibraryIcon }

export function KindIcon({ node, className = 'size-4' }: { node: Node; className?: string }) {
  const { type } = node.fields
  const Icon = type === 'まとめ' ? NotebookTextIcon : type === '組織' ? Building2Icon : type === '人' ? UserIcon : isMine(node) ? PencilLineIcon : ICONS[node.kind]
  return <Icon className={cn('text-muted-foreground shrink-0', className)} aria-hidden />
}

/** 題名の下に添える、短い手がかり */
export function hint(graph: Graph, node: Node) {
  const f = node.fields
  switch (node.kind) {
    case 'トピック': {
      const issues = graph.issues(node.id)
      if (issues.every((i) => i.title === WHOLE)) return issues.length ? '争点はまだ分けていません' : '争点はまだありません'
      return `争点: ${issues.map((i) => i.title).join('、')}`
    }
    case '争点': {
      const who = graph.answers(node.id).flatMap((s) => s.nodes).filter((n) => n.fields.who).length
      return [who ? countOf(who, '意見') : '意見はまだありません', graph.opinions(node.id).length > 0 && '自分の意見あり'].filter(Boolean).join('・')
    }
    case '根拠': return [f.type, f.reliability && `信頼度${f.reliability}`, f.date].filter(Boolean).join('・')
    case '発言者': return [f.type, countOf(graph.from(node.id, '意見').length, '意見')].filter(Boolean).join('・')
    case '情報源': return [f.category, f.reliability && `信頼度${f.reliability}`].filter(Boolean).join('・')
    case '意見': return isMine(node) ? `自分の意見・${f.date ?? ''}` : f.who ? node.title : (f.status ?? '発表で未確認')
  }
}

export function Reliability({ level }: { level: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild><Badge variant="outline" className="font-mono">{level}</Badge></TooltipTrigger>
      <TooltipContent>信頼度{level}: {RELIABILITY_HELP[level] ?? '未定義'}</TooltipContent>
    </Tooltip>
  )
}

/** ノードへの入口。どの一覧でも同じ形にする */
export function NodeRow({ node, current = false }: { node: Node; current?: boolean }) {
  const { graph, go } = useUi()
  const note = hint(graph, node)
  return (
    <button aria-current={current ? 'page' : undefined} onClick={() => go({ name: 'node', id: node.id })}
      className="hover:bg-accent focus-visible:ring-ring/50 flex w-full items-start gap-2 rounded-md px-2 py-1.5 text-left outline-none focus-visible:ring-2">
      <KindIcon node={node} className="mt-0.5 size-4" />
      <span className="min-w-0 flex-1">
        <span className="block leading-5">{nameOf(node)}</span>
        {note && <span className="text-muted-foreground mt-0.5 block text-xs">{note}</span>}
      </span>
      {node.fields.checked && <CheckIcon className="text-primary mt-0.5 size-4 shrink-0" aria-label="自分で確かめた" />}
    </button>
  )
}

export function Choice({ value, onChange, options, label }: {
  value: string | undefined
  onChange: (value: string) => void
  options: { value: string; label: string }[]
  label: string
}) {
  return (
    <Select value={value ?? ''} onValueChange={onChange}>
      <SelectTrigger size="sm" aria-label={label}><SelectValue placeholder={label} /></SelectTrigger>
      <SelectContent>{options.map((o) => <SelectItem key={o.value} value={o.value}>{o.label}</SelectItem>)}</SelectContent>
    </Select>
  )
}

export function Page({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <div className="h-full overflow-auto">
      <h1 className="px-6 pt-5 text-lg font-semibold">{title}</h1>
      {children}
    </div>
  )
}
