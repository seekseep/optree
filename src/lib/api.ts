import { invoke } from '@tauri-apps/api/core'

export const KINDS = ['事実', '数値', '主張', '感情', '歴史', '文化・宗教'] as const
export const RELIABILITIES = ['A', 'B', 'C'] as const
export const RELIABILITY_HELP: Record<string, string> = {
  A: '当事者や公的機関の一次資料',
  B: '出どころの分かる報道、研究、記録',
  C: '出どころを確かめきれない情報',
}

export type Item = {
  id: string; topic: string; kind: string; reliability: string; source: string; date: string; url: string
  retrieved: string; screenshot: string | null; checked: string | null; title: string; body: string
}
export type Source = {
  id: string; name: string; url: string; provides: string; reliability: string; status: string; category: string
}
export type Holder = { name: string; stance: string; reason: string; refs: string[] }
export type Branch = { stance: string; confirmed: boolean; holders: Holder[]; refs: string[] }
export type Topic = {
  id: string; dir: string; title: string; priority: string; next: string; reason: string; status: string
  files: string[]; branches: Branch[]
}
export type Opinion = {
  topic: string; file: string; date: string; next_review: string; refs: string[]
  view: string; reason: string; doubt: string; change: string
}
export type Mark = '大事' | '注意'
export type Highlight = {
  item: string; id: string; kind: Mark; by: '自分' | 'Claude'; candidate: boolean; date: string; url: string
  capture: string; quote: string; note: string
}
/** 魚拓。残したときのページの写し */
export type Capture = { item: string; path: string; date: string; url: string }
export type Snapshot = {
  root: string; topics: Topic[]; items: Item[]; sources: Source[]; opinions: Opinion[]
  highlights: Highlight[]; captures: Capture[]; problems: string[]
}
export type Query = { text: string; topic?: string; kind?: string; reliability?: string; source?: string }
export type Hit = { target: 'data' | 'topic' | 'source' | 'opinion'; id: string; file: string; title: string }
export type Bounds = { x: number; y: number; width: number; height: number; viewport: number }
export type BackupStatus = { repo: string | null; changes: number; last: string | null }
export type Requirement = { name: string; found: string | null; ok: boolean; help: string }
export type AgentStart = { generation: number; cwd: string; mcp: { command: string; args: string[] } }
export type NewItem = Pick<Item, 'topic' | 'kind' | 'reliability' | 'source' | 'title' | 'body' | 'date' | 'url'> & { note: string }
export type NewSource = Pick<Source, 'name' | 'url' | 'provides' | 'reliability' | 'category'>
export type NewTopic = Pick<Topic, 'title' | 'priority' | 'next' | 'reason'>
export type NewPosition = { topic: string; holder: string; stance: string; reason: string; refs: string[] }
export type NewOpinion = Omit<Opinion, 'file' | 'date'>

export const api = {
  openLast: () => invoke<Snapshot | null>('open_last'),
  openFolder: (path: string) => invoke<Snapshot>('open_folder', { path }),
  createFolder: (path: string) => invoke<Snapshot>('create_folder', { path }),
  restoreFolder: (repo: string, path: string) => invoke<Snapshot>('restore_folder', { repo, path }),
  refresh: () => invoke<Snapshot>('refresh'),
  search: (query: Query) => invoke<Hit[]>('search', { query }),
  readDoc: (path: string) => invoke<string>('read_doc', { path }),
  writeDoc: (path: string, base: string, text: string) => invoke<void>('write_doc', { path, base, text }),
  addItem: (item: NewItem) => invoke<string>('add_item', { item }),
  updateItem: (id: string, patch: { kind?: string; reliability?: string; checked?: boolean }) =>
    invoke<void>('update_item', { id, patch }),
  attachImage: (id: string, extension: string, bytes: Uint8Array) =>
    invoke<string>('attach_image', { id, extension, bytes: Array.from(bytes) }),
  addSource: (source: NewSource) => invoke<string>('add_source', { source }),
  addTopic: (topic: NewTopic) => invoke<string>('add_topic', { topic }),
  addPosition: (position: NewPosition) => invoke<void>('add_position', { position }),
  addOpinion: (opinion: NewOpinion) => invoke<string>('add_opinion', { opinion }),
  browserOpen: (url: string, bounds: Bounds) => invoke<void>('browser_open', { url, bounds }),
  browserPlace: (bounds: Bounds | null) => invoke<void>('browser_place', { bounds }),
  browserStep: (action: 'back' | 'forward' | 'reload') => invoke<void>('browser_step', { action }),
  browserClose: () => invoke<void>('browser_close'),
  /** 横に長いページを、枠に収まるように縮める */
  browserFit: () => invoke<void>('browser_fit'),
  /** ページに印を描き、見つからなかったハイライトの番号を受け取る */
  browserPaint: (item: string) => invoke<string[]>('browser_paint', { item }),
  browserReveal: (id: string) => invoke<void>('browser_reveal', { id }),
  captureSave: (item: string) => invoke<Capture>('capture_save', { item }),
  captureOpen: (path: string) => invoke<void>('capture_open', { path }),
  addHighlight: (item: string, kind: Mark) => invoke<string>('add_highlight', { item, kind }),
  updateHighlight: (item: string, id: string, patch: { kind?: Mark; keep?: boolean; note?: string }) =>
    invoke<void>('update_highlight', { item, id, patch }),
  removeHighlight: (item: string, id: string) => invoke<void>('remove_highlight', { item, id }),
  backupStatus: () => invoke<BackupStatus>('backup_status'),
  backupConnect: (repo: string) => invoke<void>('backup_connect', { repo }),
  backupSave: () => invoke<void>('backup_save'),
  agentRequirements: () => invoke<Requirement[]>('agent_requirements'),
  agentStart: () => invoke<AgentStart>('agent_start'),
  agentSend: (generation: number, line: string) => invoke<void>('agent_send', { generation, line }),
  agentStop: () => invoke<void>('agent_stop'),
}

/** 木の幹に添える数。確かめた原本、根拠を確かめた立場、振り返りの回数から数える。意見の強さや正しさではない */
export function growth(topic: Topic, snapshot: Snapshot) {
  const checked = new Set(snapshot.items.filter((i) => i.topic === topic.id && i.checked).map((i) => i.id))
  const stances = topic.branches.filter((b) => b.confirmed)
  const known = stances.filter((b) => b.refs.some((r) => checked.has(r))).length
  const reviews = snapshot.opinions.filter((o) => o.topic === topic.id).length
  return { checked: checked.size, known, stances: stances.length, reviews }
}
