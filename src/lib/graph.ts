import type { Kind, Node, Snapshot } from './api'

export const today = () => new Date().toLocaleDateString('sv-SE')

/** 利用者自身の意見の who(store.rs の ME)。ほかの人の意見の who には、Rust側が発言者の名前を入れる */
export const isMine = (node: Node) => node.kind === '意見' && node.fields.who === '自分'

/** ほかの人の意見は、答えよりもだれのものかを先に見せる */
export const nameOf = (node: Node) => (node.kind === '意見' && !isMine(node) && node.fields.who) || node.title

/** トピック全体への賛否を入れる争点(store.rs の WHOLE) */
export const WHOLE = '全体としてどうするか'

/** 数を、意見や争点に合う形で書く */
export const countOf = (n: number, what: string) => `${n}${n < 10 ? 'つ' : ''}の${what}`

/** ノードのつながりを、画面から引きやすい形にしたもの */
export class Graph {
  readonly byId: Map<string, Node>
  private incoming = new Map<string, Node[]>()

  constructor(readonly nodes: Node[]) {
    this.byId = new Map(nodes.map((n) => [n.id, n]))
    for (const node of nodes) {
      for (const to of new Set([...node.refs.map((r) => r.to), ...(node.fixed ? [node.fixed] : [])])) {
        this.incoming.set(to, [...(this.incoming.get(to) ?? []), node])
      }
    }
  }

  /** このノードが参照しているノード */
  to(node: Node, label?: string) {
    return node.refs.filter((r) => !label || r.label === label).flatMap((r) => this.byId.get(r.to) ?? [])
  }

  /** このノードを参照しているノード。固定されたノードも含む */
  from(id: string, kind?: Kind) {
    return (this.incoming.get(id) ?? []).filter((n) => !kind || n.kind === kind)
  }

  private fixed(home: string, kind: Kind) {
    return this.from(home, kind).filter((n) => n.fixed === home)
  }

  /** 固定されている先。外側から順に、争点ならトピック、意見ならトピックと争点 */
  homes(node: Node): Node[] {
    const home = node.fixed ? this.byId.get(node.fixed) : undefined
    return home ? [...this.homes(home), home] : []
  }

  /** ノードと一緒に消えるノード */
  inside(node: Node): Node[] {
    return this.from(node.id).filter((n) => n.fixed === node.id).flatMap((n) => [n, ...this.inside(n)])
  }

  /** トピックの中で意見が分かれている問い */
  issues(topic: string) {
    return this.fixed(topic, '争点')
  }

  /** 争点についての自分の意見。新しい版が後に来る */
  opinions(issue: string) {
    return this.fixed(issue, '意見').filter(isMine).sort((a, b) => (a.fields.date ?? '').localeCompare(b.fields.date ?? '') || number(a) - number(b))
  }

  /** 争点への、ほかの人や団体の答え。同じ答えをまとめる */
  answers(issue: string) {
    const groups = new Map<string, Node[]>()
    for (const node of this.fixed(issue, '意見').filter((n) => !isMine(n))) groups.set(node.title, [...(groups.get(node.title) ?? []), node])
    return [...groups].map(([title, nodes]) => ({ title, nodes }))
  }

  /** 名前に言葉を含むノード。「@」の候補に使う */
  named(word: string, limit = 8) {
    const key = word.toLowerCase()
    const rank = (n: Node) => (nameOf(n).toLowerCase().startsWith(key) ? 0 : 1) + (n.kind === 'トピック' ? 0 : 2)
    return this.nodes.filter((n) => nameOf(n).toLowerCase().includes(key)).sort((a, b) => rank(a) - rank(b)).slice(0, limit)
  }

  /** 文の中の「@題名」が指すノード。同じ名前がいくつかあれば、すべて返す */
  mentioned(text: string) {
    return [...text.matchAll(/[@@]/g)].flatMap(({ index }) => {
      const rest = text.slice(index + 1)
      const hits = this.nodes.filter((n) => nameOf(n) && rest.startsWith(nameOf(n)))
      const longest = Math.max(...hits.map((n) => nameOf(n).length))
      return hits.filter((n) => nameOf(n).length === longest).slice(0, 5)
    })
  }

  /** 発言者の、争点ごとの意見。同じ発言者の答えを、争点をまたいで見る */
  spoken(speaker: string) {
    return this.from(speaker, '意見').map((node) => ({ node, homes: this.homes(node) }))
  }

  topics() {
    return this.nodes.filter((n) => n.kind === 'トピック')
  }

  /** 見直す日が来たトピック */
  due() {
    return this.nodes.filter((n) => {
      if (n.kind !== 'トピック') return false
      const reviews = this.issues(n.id).flatMap((i) => this.opinions(i.id).at(-1)?.fields.review ?? [])
      return (reviews.length ? reviews : [n.fields.review]).some((day) => !!day && day <= today())
    })
  }

  /** トピックにまだ足りないもの。1つだけ、先にするとよいものを返す */
  missing(topic: Node) {
    const infos = this.to(topic, '枝').filter((n) => n.kind === '根拠' && n.fields.type !== 'まとめ')
    const issues = this.issues(topic.id)
    const known = (issue: Node) => this.answers(issue.id).filter((s) => s.nodes.some((n) => n.fields.who)).length
    const [none, one] = [0, 1].map((count) => issues.find((i) => known(i) === count))
    const unseen = infos.filter((n) => n.fields.url && !n.fields.checked).length
    if (!infos.length) return '資料はまだありません。'
    if (!issues.length) return '争点は、まだ洗い出していません。'
    if (issues.length === 1 && issues[0].title === WHOLE && known(issues[0]) > 2) return '争点は、まだ分けていません。'
    if (none) return `「${none.title}」に、だれがどう答えているかは、まだ入っていません。`
    if (one) return `「${one.title}」への答えは、まだ1つだけです。`
    if (!issues.some((i) => this.opinions(i.id).length)) return '自分の意見はまだ書いていません。'
    if (unseen) return `自分の目で確かめていない根拠が${unseen}件あります。`
    return ''
  }
}

const number = (node: Node) => Number(node.id.slice(1))

export const graphOf = (snapshot: Snapshot) => new Graph(snapshot.nodes)
