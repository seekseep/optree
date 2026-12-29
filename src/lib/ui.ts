import { createContext, useContext } from 'react'
import type { Snapshot } from './api'
import type { Graph } from './graph'

/** メインに出すもの。ツリー(idが無ければ全体)か、ノードの中身か、根拠の原本 */
export type View =
  | { name: 'tree'; id?: string }
  | { name: 'node'; id: string }
  | { name: 'original'; id: string }
  /** 情報源の一覧 */
  | { name: 'library' }
  | { name: 'profile' }
  /** トピック。候補を見て選び、新たに探す */
  | { name: 'candidates' }
  | { name: 'settings' }

export type Ui = {
  snapshot: Snapshot
  graph: Graph
  view: View
  go: (view: View) => void
  reload: () => Promise<void>
  /** 押したボタンが依頼そのものなので、すぐに送る。Claudeが答えている間は入力欄に入れる */
  send: (text: string) => void
}

/** データフォルダを開くまでは null */
export const UiContext = createContext<Ui | null>(null)

export function useUi() {
  const ui = useContext(UiContext)
  if (!ui) throw new Error('UiContext がありません')
  return ui
}
