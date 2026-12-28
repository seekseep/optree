import { PlusIcon } from 'lucide-react'
import { AddTopic } from '@/components/forms'
import { NextStep, Page, ReliabilityBar } from '@/components/parts'
import { Button } from '@/components/ui/button'
import { growth } from '@/lib/api'
import { useUi } from '@/lib/ui'

const today = () => new Date().toLocaleDateString('sv-SE')

export function Home() {
  const { snapshot, go } = useUi()
  const latest = snapshot.topics.flatMap((t) => snapshot.opinions.filter((o) => o.topic === t.id).at(-1) ?? [])
  const due = latest.filter((o) => o.next_review && o.next_review <= today())
  return (
    <Page
      title="自分の意見の木"
      lead="自分の目で見る。継続して見る。他の立場を知る。"
      actions={<AddTopic trigger={<Button size="sm" variant="outline"><PlusIcon />トピックを加える</Button>} />}
    >
      {snapshot.problems.length > 0 && (
        <div role="alert" className="border-b px-6 py-3">
          <p className="font-medium">読めなかったファイルがあります</p>
          <ul className="text-muted-foreground mt-1">{snapshot.problems.map((p) => <li key={p}>{p}</li>)}</ul>
        </div>
      )}
      {due.length > 0 && (
        <section className="border-b px-6 py-4">
          <h2 className="font-semibold">見直す日が来た意見</h2>
          <ul className="mt-2 grid gap-1">
            {due.map((o) => (
              <li key={o.topic}>
                <button className="hover:bg-accent -mx-2 w-full rounded-md px-2 py-1.5 text-left" onClick={() => go({ name: 'topic', id: o.topic, tab: 'opinion' })}>
                  <span className="font-medium">{snapshot.topics.find((t) => t.id === o.topic)?.title}</span>
                  <span className="text-muted-foreground ml-3">{o.date}に書いた意見</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {snapshot.topics.length === 0 ? (
        <NextStep title="まず、知りたいトピックを1つ加えましょう" action={<AddTopic trigger={<Button><PlusIcon />トピックを加える</Button>} />}>
          ニュースで気になったことや、暮らしや仕事に関わることから選べます。加えたら、情報を集めて立場ごとの意見を見ていきます。
        </NextStep>
      ) : <table className="w-full">
        <thead className="bg-background text-muted-foreground sticky top-0 z-10 text-left text-xs">
          <tr className="*:border-b *:px-3 *:py-2 *:font-medium *:whitespace-nowrap *:first:pl-6 *:last:pr-6">
            <th>トピック</th><th>次の動き</th><th>立場</th><th>データの信頼度</th><th>原本を確認</th><th>振り返り</th>
          </tr>
        </thead>
        <tbody>
          {snapshot.topics.map((topic) => {
            const items = snapshot.items.filter((i) => i.topic === topic.id)
            const grown = growth(topic, snapshot)
            return (
              <tr key={topic.id} className="hover:bg-muted/50 *:border-b *:px-3 *:py-2.5 *:align-top *:first:pl-6 *:last:pr-6">
                <td className="min-w-52">
                  <button className="text-left font-medium underline-offset-4 hover:underline" onClick={() => go({ name: 'topic', id: topic.id })}>{topic.title}</button>
                </td>
                <td className="text-muted-foreground">{topic.next}</td>
                <td className="whitespace-nowrap tabular-nums">
                  {grown.stances ? `${grown.stances}` : <span className="text-muted-foreground">{topic.branches.length ? '未確認' : 'なし'}</span>}
                </td>
                <td><ReliabilityBar items={items} /></td>
                <td className="whitespace-nowrap tabular-nums">{grown.checked} / {items.length}</td>
                <td className="whitespace-nowrap tabular-nums">{grown.reviews}回</td>
              </tr>
            )
          })}
        </tbody>
      </table>}
    </Page>
  )
}
