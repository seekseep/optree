import { invoke } from '@tauri-apps/api/core'

export const KINDS = ['トピック', '争点', '意見', '発言者', '根拠', '情報源'] as const
export type Kind = (typeof KINDS)[number]
export const TYPES = ['事実', '数値', '主張', '感情', '歴史', '文化・宗教', 'まとめ'] as const
export const RELIABILITIES = ['A', 'B', 'C'] as const
export const RELIABILITY_HELP: Record<string, string> = {
  A: '当事者や公的機関の一次資料',
  B: '出どころの分かる報道、研究、記録',
  C: '出どころを確かめきれないもの',
}

export type Ref = { label: string; to: string }
export type Node = {
  id: string; kind: Kind; title: string; body: string
  /** 争点が属するトピックか、意見が属する争点。普通のノードには無い */
  fixed: string | null
  refs: Ref[]
  fields: Partial<Record<string, string>>
  image: string | null
}
export type Mark = '大事' | '注意'
export type Highlight = {
  item: string; id: string; kind: Mark; by: '自分' | 'Claude'; candidate: boolean; date: string; url: string
  capture: string; quote: string; note: string
}
/** スナップショット。残したときのページの写し */
export type Capture = { item: string; path: string; date: string; url: string }
/** トピックの候補 */
export type Candidate = {
  title: string; decides: string; place: string; stage: string; date: string; reason: string
  /** はじめに見せるもの */
  picked: boolean
  official: string; url: string
}
export type Snapshot = {
  root: string
  nodes: Node[]; highlights: Highlight[]; captures: Capture[]; candidates: Candidate[]
  /** プロフィールを書いてあるか */
  profile: boolean
  problems: string[]
}
export const PROFILE_ITEMS = ['area', 'age', 'gender', 'family', 'work'] as const
/** other は、利用者がファイルに書き足した行 */
export type Profile = { items: Partial<Record<(typeof PROFILE_ITEMS)[number], string>>; other: string[] }
export type Query = { text: string; kind?: Kind; near?: string; limit?: number }
export type NodePatch = { title?: string; body?: string; base?: string; fields?: Record<string, string>; checked?: boolean }
export type Bounds = { x: number; y: number; width: number; height: number; viewport: number }
export type BackupStatus = { repo: string | null; changes: number; last: string | null }
export type Requirement = { name: string; found: string | null; ok: boolean; help: string }
export type AgentStart = { generation: number; cwd: string; mcp: { command: string; args: string[] }; plugin: string }

export const api = {
  openLast: () => invoke<Snapshot | null>('open_last'),
  openFolder: (path: string) => invoke<Snapshot>('open_folder', { path }),
  createFolder: (path: string) => invoke<Snapshot>('create_folder', { path }),
  restoreFolder: (repo: string, path: string) => invoke<Snapshot>('restore_folder', { repo, path }),
  refresh: () => invoke<Snapshot>('refresh'),
  search: (query: Query) => invoke<string[]>('search', { query }),
  updateNode: (id: string, patch: NodePatch) => invoke<void>('update_node', { id, patch }),
  /** ゴミ箱(trash)に移す。移した番号を受け取る */
  removeNode: (id: string) => invoke<string[]>('remove_node', { id }),
  attachImage: (id: string, extension: string, bytes: Uint8Array) =>
    invoke<string>('attach_image', { id, extension, bytes: Array.from(bytes) }),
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
  preferences: () => invoke<string>('preferences'),
  writePreferences: (text: string, base: string) => invoke<void>('write_preferences', { text, base }),
  profile: () => invoke<Profile>('profile'),
  /** 渡した項目だけを書き換える。空にすると消す */
  setProfile: (items: Profile['items']) => invoke<void>('set_profile', { items }),
  agentRequirements: () => invoke<Requirement[]>('agent_requirements'),
  agentStart: () => invoke<AgentStart>('agent_start'),
  agentSend: (generation: number, line: string) => invoke<void>('agent_send', { generation, line }),
  agentStop: () => invoke<void>('agent_stop'),
}
