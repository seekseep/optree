import { openUrl } from '@tauri-apps/plugin-opener'
import { PlusIcon } from 'lucide-react'
import { AddSource } from '@/components/forms'
import { Page } from '@/components/parts'
import { Button } from '@/components/ui/button'
import { useUi } from '@/lib/ui'

export function SourcesView() {
  const { snapshot } = useUi()
  const categories = [...new Set(snapshot.sources.map((s) => s.category))]
  const used = new Set(snapshot.items.map((i) => i.source))
  return (
    <Page
      title="情報源"
      lead={`${snapshot.sources.length}件のうち${snapshot.sources.filter((s) => used.has(s.id)).length}件を使用中`}
      actions={<AddSource trigger={<Button size="sm" variant="outline"><PlusIcon />情報源を加える</Button>} />}
    >
      <table className="w-full">
        <thead className="bg-background text-muted-foreground sticky top-0 text-left text-xs">
          <tr className="*:border-b *:px-3 *:py-2 *:font-medium *:first:pl-6"><th>情報源</th><th>取れるデータ</th><th className="whitespace-nowrap">基本の信頼度</th><th className="whitespace-nowrap">データ</th></tr>
        </thead>
        {categories.map((category) => (
          <tbody key={category}>
            <tr><th colSpan={4} className="bg-muted/50 border-b px-6 py-1.5 text-left font-medium">{category}</th></tr>
            {snapshot.sources.filter((s) => s.category === category).map((s) => (
              <tr key={s.id} className="*:border-b *:px-3 *:py-2 *:align-top *:first:pl-6">
                <td><button className="text-left underline-offset-4 hover:underline" onClick={() => openUrl(s.url)}>{s.name}</button><span className="text-muted-foreground ml-2 font-mono text-xs">{s.id}</span></td>
                <td className="text-muted-foreground">{s.provides}</td>
                <td>{s.reliability}</td>
                <td className="tabular-nums">{snapshot.items.filter((i) => i.source === s.id).length}</td>
              </tr>
            ))}
          </tbody>
        ))}
      </table>
    </Page>
  )
}
