import { useEffect, useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Page } from '@/components/parts'
import { PlaceHelp } from '@/components/place-help'
import { PlaceInput } from '@/components/places'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { api, PROFILE_ITEMS, type Profile } from '@/lib/api'
import { useUi } from '@/lib/ui'

const FIELDS: Record<(typeof PROFILE_ITEMS)[number], { label: string; use: string; example: string }> = {
  area: { label: '住民票のある場所', use: 'トピックを集める場所。市区町村まで', example: '札幌市' },
  age: { label: '年齢', use: '年金、教育、医療など', example: '30代' },
  gender: { label: '性別', use: '対象が性別で分かれる制度', example: '' },
  family: { label: '家族構成', use: '子育て、介護、税の控除など', example: '夫婦と子ども1人' },
  work: { label: '仕事', use: '税、社会保険、契約のルールなど', example: '会社員' },
}

/** プロフィール。チャットで答えた内容を、いつでも見て直せる */
export function ProfileView({ onSaved }: { onSaved: () => void }) {
  const { snapshot, send } = useUi()
  const [saved, setSaved] = useState<Profile | null>(null)
  // 書きかえた項目だけを持ち、その間にClaudeが直したほかの項目を上書きしない
  const [edit, setEdit] = useState<Profile['items']>({})
  useEffect(() => { void api.profile().then(setSaved, (e) => toast.error(String(e))) }, [snapshot])
  if (!saved) return null
  const changed = PROFILE_ITEMS.filter((key) => edit[key] !== undefined && edit[key].trim() !== (saved.items[key] ?? ''))
  const save = async (event: FormEvent) => {
    event.preventDefault()
    try {
      await api.setProfile(Object.fromEntries(changed.map((key) => [key, edit[key]])))
      setSaved(await api.profile())
      setEdit({})
      onSaved()
      toast.success('プロフィールを保存しました')
    } catch (e) {
      toast.error(String(e))
    }
  }
  const field = (key: (typeof PROFILE_ITEMS)[number]) => ({
    id: `profile-${key}`, autoComplete: 'off', placeholder: FIELDS[key].example && `例: ${FIELDS[key].example}`, value: edit[key] ?? saved.items[key] ?? '',
  })
  return (
    <Page title="プロフィール">
      <form className="max-w-xl px-6 pt-1 pb-6" onSubmit={save}>
        <p className="text-muted-foreground leading-6">
          関わりのありそうなトピックを選ぶために使います。答えたくない項目は、空のままで大丈夫です。候補を選ぶときにClaudeに送り、GitHubのバックアップには送りません。
        </p>
        <div className="mt-5 grid gap-4">
          {PROFILE_ITEMS.map((key) => (
            <div key={key} className="grid gap-1.5">
              <div className="flex h-6 items-center gap-2">
                <Label htmlFor={`profile-${key}`}>{FIELDS[key].label}</Label>
                {key === 'area' && <span className="-mx-1.5 flex"><PlaceHelp /></span>}
                <span className="text-muted-foreground text-xs">{FIELDS[key].use}</span>
              </div>
              {key === 'area'
                ? <PlaceInput {...field(key)} onValue={(value) => setEdit({ ...edit, [key]: value })} />
                : <Input {...field(key)} onChange={(e) => setEdit({ ...edit, [key]: e.target.value })} />}
            </div>
          ))}
        </div>
        {saved.other.length > 0 && (
          <div className="mt-5">
            <p className="text-muted-foreground">profile.md に書き足したこと</p>
            <ul className="mt-1 list-disc pl-5">{saved.other.map((line) => <li key={line}>{line}</li>)}</ul>
          </div>
        )}
        <div className="mt-5 flex gap-2">
          {changed.length > 0 ? <>
            <Button type="submit" size="sm">保存する</Button>
            <Button type="button" size="sm" variant="outline" onClick={() => setEdit({})}>やめる</Button>
          </> : saved.items.area && (
            <Button type="button" size="sm" variant="outline" onClick={() => send('プロフィールをもとに、トピックの候補を探してください。')}>この内容でトピックを探す</Button>
          )}
        </div>
      </form>
    </Page>
  )
}
