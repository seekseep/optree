import type { Kind, Node, Snapshot } from './api'

export const today = () => new Date().toLocaleDateString('sv-SE')

/** 立場は、考え方よりもだれのものかを先に見せる */
export const nameOf = (node: Node) => (node.kind === '立場' && node.fields.who) || node.title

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

  fixed(topic: string, kind: Kind) {
    return this.from(topic, kind).filter((n) => n.fixed === topic)
  }

  /** 新しい版が後に来る */
  opinions(topic: string) {
    return this.fixed(topic, '自分の意見').sort((a, b) => (a.fields.date ?? '').localeCompare(b.fields.date ?? '') || number(a) - number(b))
  }

  /** 考え方が同じ人や団体をまとめる */
  stances(topic: string) {
    const groups = new Map<string, Node[]>()
    for (const node of this.fixed(topic, '立場')) groups.set(node.title, [...(groups.get(node.title) ?? []), node])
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

  /** ほかのトピックの枝ではないトピック */
  roots() {
    return this.nodes.filter((n) => n.kind === 'トピック' && !this.from(n.id, 'トピック').length)
  }

  /** 見直す日が来たトピック */
  due() {
    return this.nodes.filter((n) => {
      if (n.kind !== 'トピック') return false
      const review = this.opinions(n.id).at(-1)?.fields.review ?? n.fields.review
      return !!review && review <= today()
    })
  }

  /** トピックにまだ足りないもの。1つだけ、先にするとよいものを返す */
  missing(topic: Node) {
    const infos = this.to(topic, '枝').filter((n) => n.kind === '情報' && n.fields.type !== 'まとめ')
    const stances = this.stances(topic.id).filter((s) => s.nodes.some((n) => n.fields.who))
    const unseen = infos.filter((n) => n.fields.url && !n.fields.checked).length
    if (!infos.length) return '情報はまだありません。'
    if (!stances.length) return 'だれがどう考えているかは、まだ入っていません。'
    if (stances.length === 1) return '立場はまだ1つだけです。'
    if (!this.opinions(topic.id).length) return '自分の考えはまだ書いていません。'
    if (unseen) return `自分の目で確かめていない情報が${unseen}件あります。`
    return ''
  }
}

const number = (node: Node) => Number(node.id.slice(1))

export const graphOf = (snapshot: Snapshot) => new Graph(snapshot.nodes)
