import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { api, type Snapshot } from './api'
import type { Chat, Choice } from './chat'
import { graphOf } from './graph'
import type { View } from './ui'

export type Host = {
  chat: Chat
  go: (view: View) => void
  /** フォルダを開く。できなければ、optreeが理由を話してからもう一度聞く */
  open: (run: () => Promise<Snapshot>) => void
}

/** 最後に見ていたトピック。次に開いたときの声かけに使う */
const lastKey = (root: string) => `last:${root}`
export const remember = (root: string, topic: string) => localStorage.setItem(lastKey(root), topic)

/** データを置く場所を決める。まだClaudeにはつながない */
export function askFolder({ chat, open: openWith }: Host, error?: string) {
  const pick = async (title: string, run: (path: string) => Promise<Snapshot>) => {
    const path = await open({ directory: true, title })
    if (path) openWith(() => run(path))
    else ask('フォルダを選ばずに戻りました。')
  }
  const restore = () => chat.say('バックアップしたリポジトリの名前を、「ユーザー名/リポジトリ名」の形で入れてください。', [
    { label: 'やめる', run: () => ask('') },
  ], (repo) => {
    chat.say('次に、復元先にする空のフォルダを選んでください。', [
      { label: 'フォルダを選ぶ', run: () => void pick('復元先の空のフォルダを選ぶ', (path) => api.restoreFolder(repo.trim(), path)) },
    ])
  })
  const ask = (before: string): void => chat.say(`${before}データを保存するフォルダを、このPCの中から選んでください。`, [
    { label: '新しく作る', run: () => void pick('空のフォルダを選ぶ', api.createFolder) },
    { label: '前に作ったフォルダを開く', run: () => void pick('データフォルダを選ぶ', api.openFolder) },
    { label: 'GitHubのバックアップから戻す', run: restore },
  ], () => ask('それを始めるために、先に保存する場所を決めましょう。'))
  if (error) ask(`開けませんでした。\n\n${error}\n\n`)
  else ask('こんにちは、optreeです。気になることを一緒に調べながら、自分の意見の木を作っていきます。\n\n最初に、')
}

/** 開いたときの声かけ。決まった文なので、Claudeの準備ができていなくても話せる */
export async function greet(host: Host, snapshot: Snapshot, fresh: boolean) {
  const { chat, go } = host
  const tools = await api.agentRequirements().catch(() => [])
  const lacking = tools.filter((t) => !t.ok)
  if (lacking.length) {
    const again = { label: '入れたので、もう一度調べる', run: () => void greet(host, snapshot, fresh) }
    const names = lacking.map((t) => t.name).join('、')
    return chat.say(`Claudeにつなぐには、このPCに ${names} が必要です。`, [
      ...lacking.map((t) => ({ label: `${t.name}の入れ方を見る`, run: () => { void openUrl(t.help); chat.say('入れ方のページをブラウザで開きました。', [again]) } })),
      again,
    ])
  }

  if (snapshot.migrated === 'folder') {
    chat.say('データを新しい形で「nodes」フォルダに写しました。元のファイルはそのまま残っています。')
  } else if (snapshot.migrated === 'kinds') {
    chat.say('データを新しい形にそろえました。「立場」は、争点への「意見」になりました。だれの意見かは「発言者」として、ライブラリに並びます。前のファイルは「nodes-before-opinions」フォルダに残しています。')
  }

  const graph = graphOf(snapshot)
  const topics = graph.topics()
  const begin: Choice = {
    label: '気になっていることがある',
    run: () => chat.say('どんなことですか？ ひとことで大丈夫です。\n\nたとえば「給食費」「消費税」「近所の再開発」のように書いてください。'),
  }
  const find: Choice = snapshot.profile
    ? { label: 'トピックを探す', say: '前に答えたプロフィールをもとに、トピックの候補を探してください。' }
    : {
        label: 'トピックを探す',
        run: () => chat.say('いま決まろうとしていることの中から、関わりのありそうなものを探します。まず、どこの選挙で投票しますか？「札幌市」のように、市区町村で教えてください。\n\n答えはこのPCに保存し、候補を選ぶときに、会話と一緒にClaudeに送ります。答えたくないことは飛ばせます。'),
      }
  if (!topics.length) {
    const hello = fresh ? 'フォルダができました。' : 'こんにちは。'
    return chat.say(`${hello}最初に何をしたいですか？`, [find, begin, { label: '何ができるか知りたい', run: explain }])
  }

  const due = graph.due()[0]
  const last = graph.byId.get(localStorage.getItem(lastKey(snapshot.root)) ?? '')
  const topic = due ?? (last?.kind === 'トピック' ? last : topics.length === 1 ? topics[0] : undefined)
  const other: Choice = {
    label: '別のことを始める',
    run: () => chat.say('わかりました。何をしますか？', [find, begin]),
  }
  if (!topic) {
    return chat.say(`こんにちは。トピックが${topics.length}件あります。右のツリーから選ぶか、何をしたいか教えてください。`, [find, begin])
  }
  if (due) {
    return chat.say(`おかえりなさい。「${due.title}」を見直す日が来ました。前に書いた意見を、いまの目で読み直しませんか？`, [
      { label: '見直す', say: `${due.id}「${due.title}」の、前に書いた意見を見直したいです。` },
      other,
    ])
  }
  const missing = graph.missing(topic)
  chat.say(`おかえりなさい。前回は「${topic.title}」を見ていました。${missing}続きをしますか？`, [
    { label: '続きをする', say: `${topic.id}「${topic.title}」の続きをしたいです。次にすることを1つ提案してください。` },
    { label: 'ツリーを見る', run: () => { go({ name: 'tree', id: topic.id }); chat.say('右に開きました。気になるところがあれば聞いてください。') } },
    other,
  ])

  function explain() {
    chat.say('気になることを調べて、自分の意見を作る道具です。\n\n1. 簡単なプロフィールから、関わりのあるトピックを選ぶ\n2. 何が争点かを洗い出す\n3. 争点ごとに、いろいろな人の意見を見る\n4. その根拠を、原本で確かめる\n\n最後に自分の意見を残し、日を置いて見直します。どれもここで頼めます。', [find, begin])
  }
}
