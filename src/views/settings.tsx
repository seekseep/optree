import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Page } from '@/components/parts'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { api, type BackupStatus, type Requirement, type Snapshot } from '@/lib/api'
import { useUi } from '@/lib/ui'

export function SettingsView({ onOpen }: { onOpen: (open: () => Promise<Snapshot>) => void }) {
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
  const change = async () => {
    const path = await open({ directory: true, title: 'データフォルダを選ぶ' })
    if (path) onOpen(() => api.openFolder(path))
  }

  return (
    <Page title="設定">
      <div className="max-w-2xl divide-y px-6 *:py-6">
        <section>
          <h2 className="font-semibold">データフォルダ</h2>
          <p className="text-muted-foreground mt-1 break-all">{snapshot.root}</p>
          <Button size="sm" variant="outline" className="mt-3" onClick={change}>別のフォルダを開く</Button>
        </section>
        <section>
          <h2 className="font-semibold">GitHubへのバックアップ</h2>
          <p className="text-muted-foreground mt-1 leading-6">
            自分の意見を含むすべてのデータを、非公開のリポジトリへ送ります。公開リポジトリには送りません。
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
