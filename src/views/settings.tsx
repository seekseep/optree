import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Page } from '@/components/parts'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { api, type BackupStatus, type Requirement, type Snapshot } from '@/lib/api'
import { useUi } from '@/lib/ui'

/** データフォルダの1つのファイルを、文章のまま読み書きする欄 */
function Notes({ title, help, placeholder, load, store, onSaved }: {
  title: string; help: string; placeholder: string
  load: () => Promise<string>
  store: (text: string, base: string) => Promise<void>
  onSaved: (text: string) => void
}) {
  const { snapshot } = useUi()
  const [saved, setSaved] = useState('')
  // 編集を始めたときの中身と、書きかけの文
  const [edit, setEdit] = useState<{ base: string; text: string } | null>(null)
  useEffect(() => { void load().then(setSaved, (e) => toast.error(String(e))) }, [load, snapshot])
  const save = async () => {
    if (!edit) return
    try {
      await store(edit.text, edit.base)
      setSaved(edit.text)
      setEdit(null)
      onSaved(edit.text)
      toast.success(`${title}を保存しました`)
    } catch (e) {
      toast.error(String(e))
    }
  }
  return (
    <section>
      <h2 className="font-semibold">{title}</h2>
      <p className="text-muted-foreground mt-1 leading-6">{help}</p>
      <Textarea aria-label={title} className="mt-3 min-h-28" placeholder={placeholder} value={edit?.text ?? saved}
        onChange={(e) => setEdit({ base: edit?.base ?? saved, text: e.target.value })} />
      {edit && edit.text !== edit.base && (
        <div className="mt-3 flex gap-2">
          <Button size="sm" onClick={save}>保存する</Button>
          <Button size="sm" variant="outline" onClick={() => setEdit(null)}>やめる</Button>
        </div>
      )}
    </section>
  )
}

export function SettingsView({ onOpen, onChanged }: { onOpen: (open: () => Promise<Snapshot>) => void; onChanged: (what: string, text: string) => void }) {
  const { snapshot } = useUi()
  const [status, setStatus] = useState<BackupStatus | null>(null)
  const [tools, setTools] = useState<Requirement[] | null>(null)
  const [repo, setRepo] = useState('')
  const [busy, setBusy] = useState(false)
  const load = useCallback(() => api.backupStatus().then(setStatus, (e) => toast.error(String(e))), [])
  useEffect(() => { void load() }, [load, snapshot])
  useEffect(() => { void api.agentRequirements().then(setTools) }, [])

  const run = async (work: () => Promise<void>, done: string) => {
    setBusy(true)
    try {
      await work()
      toast.success(done)
    } catch (e) {
      toast.error(String(e), { duration: 12000 })
    } finally {
      setBusy(false)
      await load()
    }
  }
  const change = async (title: string, run: (path: string) => Promise<Snapshot>) => {
    const path = await open({ directory: true, title })
    if (path) onOpen(() => run(path))
  }

  return (
    <Page title="設定">
      <div className="max-w-2xl divide-y px-6 *:py-6">
        <section>
          <h2 className="font-semibold">データフォルダ</h2>
          <p className="text-muted-foreground mt-1 break-all">{snapshot.root}</p>
          <div className="mt-3 flex gap-2">
            <Button size="sm" variant="outline" onClick={() => change('データフォルダを選ぶ', api.openFolder)}>別のフォルダを開く</Button>
            <Button size="sm" variant="outline" onClick={() => change('空のフォルダを選ぶ', api.createFolder)}>新しく作る</Button>
          </div>
        </section>
        <Notes title="プロフィール" placeholder="例: - 投票できる所: 札幌市" load={api.profile} store={api.writeProfile} onSaved={(text) => onChanged('プロフィール', text)}
          help="トピックの候補を選ぶときに、会話と一緒にClaudeに送ります。GitHubのバックアップには送りません。空にして保存すると消えます。" />
        <Notes title="Claudeへの好み" placeholder="例: 数字には、いつの数字かを添える" load={api.preferences} store={api.writePreferences} onSaved={(text) => onChanged('好み', text)}
          help="話し方や長さの好みです。チャットで「これからは〇〇して」と頼んでも残せます。" />
        <section>
          <h2 className="font-semibold">GitHubへのバックアップ</h2>
          <p className="text-muted-foreground mt-1 leading-6">
            自分の意見を含むデータを、非公開のリポジトリへ送ります。公開リポジトリには送りません。プロフィールとトピックの候補は送りません。
          </p>
          {status?.repo ? (
            <div className="mt-3">
              <p>{status.repo}</p>
              <p className="text-muted-foreground">
                {status.changes ? `まだ送っていない変更が${status.changes}件あります` : 'すべて送ってあります'}
                {status.last && `。最後の記録は${new Date(status.last).toLocaleString('ja-JP')}`}
              </p>
              <Button size="sm" className="mt-3" disabled={busy} onClick={() => run(api.backupSave, 'バックアップしました')}>{busy ? '送っています' : 'いま送る'}</Button>
            </div>
          ) : status && (
            <form className="mt-3 flex gap-2" onSubmit={(e) => { e.preventDefault(); void run(() => api.backupConnect(repo), 'バックアップ先を決めました') }}>
              <Input required aria-label="リポジトリ" placeholder="ユーザー名/リポジトリ名" value={repo} onChange={(e) => setRepo(e.target.value)} />
              <Button type="submit" disabled={busy}>この場所にする</Button>
              <Button type="button" variant="outline" onClick={() => openUrl('https://github.com/new?name=my-opinion-tree&visibility=private')}>新しく作る</Button>
            </form>
          )}
        </section>
        <section>
          <h2 className="font-semibold">このPCに必要なもの</h2>
          <ul className="mt-2 grid gap-1.5">
            {tools?.map((t) => (
              <li key={t.name} className="flex items-center gap-3">
                <span className="w-28">{t.name}</span>
                <span className="text-muted-foreground flex-1">{t.found ? (t.ok ? t.found : `${t.found}(更新が必要です)`) : '見つかりません'}</span>
                {!t.ok && <Button size="sm" variant="outline" onClick={() => openUrl(t.help)}>入れ方を見る</Button>}
              </li>
            )) ?? <li className="text-muted-foreground">調べています</li>}
          </ul>
        </section>
      </div>
    </Page>
  )
}
