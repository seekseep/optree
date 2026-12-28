import { open } from '@tauri-apps/plugin-dialog'
import { useState } from 'react'
import { Logo } from '@/components/logo'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { api, type Snapshot } from '@/lib/api'

export function Welcome({ error, onOpen }: { error: string | null; onOpen: (open: () => Promise<Snapshot>) => void }) {
  const [repo, setRepo] = useState('')
  const pick = async (title: string, run: (path: string) => Promise<Snapshot>) => {
    const path = await open({ directory: true, title })
    if (path) onOpen(() => run(path))
  }
  return (
    <main className="flex h-full items-center justify-center p-10">
      <div className="w-full max-w-lg">
        <Logo className="text-primary mb-5 size-14" />
        <h1 className="text-3xl font-semibold tracking-tight">自分の意見の木を作る</h1>
        <p className="text-muted-foreground mt-3 leading-7">
          トピックごとに情報を集めて、立場ごとの意見も見ながら、理解を深めていきましょう。
        </p>
        <p className="text-muted-foreground mt-2 leading-7">
          まず、データを保存するフォルダをこのPCの中から選びます。
        </p>
        {error && <p role="alert" className="text-destructive mt-4 whitespace-pre-wrap">{error}</p>}
        <div className="mt-8 flex gap-2">
          <Button onClick={() => pick('空のフォルダを選ぶ', api.createFolder)}>新しく作る</Button>
          <Button variant="outline" onClick={() => pick('データフォルダを選ぶ', api.openFolder)}>フォルダを開く</Button>
        </div>
        <form
          className="mt-10 border-t pt-6"
          onSubmit={(e) => { e.preventDefault(); void pick('復元先の空のフォルダを選ぶ', (path) => api.restoreFolder(repo, path)) }}
        >
          <label htmlFor="restore" className="font-medium">GitHubのバックアップから復元する</label>
          <div className="mt-2 flex gap-2">
            <Input id="restore" required placeholder="ユーザー名/リポジトリ名" value={repo} onChange={(e) => setRepo(e.target.value)} />
            <Button type="submit" variant="outline">復元する</Button>
          </div>
        </form>
      </div>
    </main>
  )
}
