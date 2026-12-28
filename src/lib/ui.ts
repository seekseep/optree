import { createContext, useContext } from 'react'
import type { Snapshot } from './api'

export type View =
  | { name: 'home' }
  | { name: 'topic'; id: string; tab?: string }
  | { name: 'data'; id?: string; topic?: string }
  | { name: 'sources' }
  | { name: 'original'; id: string }
  | { name: 'settings' }

export type Ui = {
  snapshot: Snapshot
  view: View
  go: (view: View) => void
  reload: () => Promise<void>
  /** チャットの入力欄に文を入れる。送るかどうかは利用者が決める */
  ask: (text: string) => void
  /** 押したボタンが依頼そのものなので、すぐに送る。Claudeが答えている間は入力欄に入れる */
  send: (text: string) => void
}

export const UiContext = createContext<Ui | null>(null)

export function useUi() {
  const ui = useContext(UiContext)
  if (!ui) throw new Error('UiContext がありません')
  return ui
}
