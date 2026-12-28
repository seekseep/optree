// 原本のページの中で動かす処理。browser.rs が必要なときだけ呼び、結果のJSONを受け取る。
// アプリの機能やデータは、ここからは呼べない。
(function (op, arg) {
  if (!document.body || !/html|text\/plain/.test(document.contentType)) {
    throw new Error('このページは読み取れません(PDFはまだ対応していません)')
  }
  const SKIP = 'script,style,noscript,template,textarea,select,svg,iframe,object'
  const MARK = 'mark[data-optree]'
  const BLANK = /[\s\uFEFF]/
  const CONTEXT = 30
  /** 半分だけの絵文字などが混ざると、受け取る側で読めなくなる */
  const whole = (text) => text.replace(/[\uD800-\uDFFF]/gu, '')

  /** 画面に見えている文章を、出てくる順に集める */
  function textNodes() {
    const visible = new Map()
    const shown = (element) => {
      if (!visible.has(element)) {
        const seen = element.checkVisibility ? element.checkVisibility() : element.getClientRects().length > 0
        visible.set(element, seen && !element.closest(SKIP))
      }
      return visible.get(element)
    }
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    const nodes = []
    while (walker.nextNode()) {
      const node = walker.currentNode
      if (node.data && shown(node.parentElement)) nodes.push(node)
    }
    return nodes
  }

  const blocks = new Map()
  function blockOf(node) {
    let element = node.parentElement
    const from = element
    if (blocks.has(from)) return blocks.get(from)
    while (element !== document.body && getComputedStyle(element).display.startsWith('inline')) element = element.parentElement
    blocks.set(from, element)
    return element
  }

  /** 段落の変わり目で改行しながらつなぐ */
  function join(parts) {
    let text = ''
    let last = null
    for (const [node, piece] of parts) {
      const block = blockOf(node)
      if (last && block !== last) text += '\n'
      text += piece
      last = block
    }
    return whole(text)
  }

  /** 空白を除いた本文と、その1文字ごとの場所 */
  function squashed() {
    const nodes = textNodes()
    const places = []
    let text = ''
    for (const node of nodes) {
      for (let i = 0; i < node.data.length; i++) {
        if (BLANK.test(node.data[i])) continue
        text += node.data[i]
        places.push([node, i])
      }
    }
    return { text, places }
  }

  /** Macでは「大事」や「注意」のボタンを押した時点で選択が消えるので、最後に選んだ範囲を覚えておく */
  function watch() {
    if (window.__optree) return
    const memory = (window.__optree = { range: null, passage: null })
    document.addEventListener('selectionchange', () => {
      const selected = window.getSelection()
      if (!selected?.rangeCount || selected.isCollapsed) return
      memory.range = selected.getRangeAt(0).cloneRange()
      memory.passage = null
    })
    // ページの中を押し直したら、前の選択は取り消されたとみなす
    const forget = () => { memory.range = memory.passage = null }
    document.addEventListener('mousedown', forget, true)
  }

  function selection() {
    const memory = window.__optree ?? {}
    const selected = window.getSelection()
    const range = selected?.rangeCount && !selected.isCollapsed ? selected.getRangeAt(0) : memory.range
    const passage = memory.passage ?? (range && read(range))
    if (!passage) throw new Error('先に、原本の文章をなぞって選んでください')
    // 使い終えた選択が残っていると、次に選ばずに押したときに同じ文へ付いてしまう
    selected?.removeAllRanges()
    memory.range = memory.passage = null
    return passage
  }

  function read(range) {
    const parts = []
    for (const node of textNodes()) {
      if (!range.intersectsNode(node)) continue
      const from = node === range.startContainer ? range.startOffset : 0
      const to = node === range.endContainer ? range.endOffset : node.data.length
      if (to > from) parts.push([node, node.data.slice(from, to), from, to])
    }
    const quote = join(parts)
    if (!quote.trim()) throw new Error('選んだ場所に文章がありません')
    const { text, places } = squashed()
    const filled = parts.filter(([, piece]) => piece.trim())
    const [firstNode, , from] = filled[0]
    const [lastNode, , , to] = filled.at(-1)
    const index = (node, offset) => {
      const at = places.findIndex(([n, i]) => n === node && i >= offset)
      return at < 0 ? text.length : at
    }
    const start = index(firstNode, from)
    let end = index(lastNode, 0)
    while (end < places.length && places[end][0] === lastNode && places[end][1] < to) end++
    return {
      quote,
      before: whole(text.slice(Math.max(0, start - CONTEXT), start)),
      after: whole(text.slice(end, end + CONTEXT)),
    }
  }

  function clear() {
    for (const mark of document.querySelectorAll(MARK)) {
      const parent = mark.parentNode
      mark.replaceWith(...mark.childNodes)
      parent.normalize()
    }
  }

  /** 同じ文が何度も出るときは、前後の文字がいちばん合う場所を選ぶ */
  function find(text, { quote, before, after }) {
    const needle = [...quote].filter((c) => !BLANK.test(c)).join('')
    let best = null
    for (let at = needle ? text.indexOf(needle) : -1; at >= 0; at = text.indexOf(needle, at + 1)) {
      const end = at + needle.length
      let score = 0
      while (score < before.length && text[at - 1 - score] === before[before.length - 1 - score]) score++
      let tail = 0
      while (tail < after.length && text[end + tail] === after[tail]) tail++
      if (!best || score + tail > best.score) best = { at, end, score: score + tail }
    }
    return best
  }

  function paint(highlights) {
    // 印を描き直すとページの中の範囲がずれるので、先に文章として取り出しておく
    const memory = window.__optree
    if (memory?.range && !memory.passage) {
      try {
        memory.passage = read(memory.range)
      } catch {
        memory.range = null
      }
    }
    clear()
    const painted = []
    for (const highlight of highlights) {
      const { text, places } = squashed()
      const place = find(text, highlight)
      if (!place) continue
      const slices = []
      for (const [node, offset] of places.slice(place.at, place.end)) {
        const last = slices.at(-1)
        if (last?.node === node) last.to = offset + 1
        else slices.push({ node, from: offset, to: offset + 1 })
      }
      for (const { node, from, to } of slices) {
        if (to < node.data.length) node.splitText(to)
        const target = from > 0 ? node.splitText(from) : node
        const mark = document.createElement('mark')
        mark.dataset.optree = highlight.id
        const caution = highlight.kind === '注意'
        const style = {
          'background-color': caution ? '#ffd0b5' : '#ffe98a',
          color: '#1a1a1a',
          'text-decoration': caution ? `underline ${highlight.candidate ? 'dashed' : 'solid'} #c2410c` : 'none',
          'text-underline-offset': '3px',
        }
        for (const [key, value] of Object.entries(style)) mark.style.setProperty(key, value, 'important')
        target.replaceWith(mark)
        mark.append(target)
      }
      painted.push(highlight.id)
    }
    return painted
  }

  function reveal(id) {
    const mark = [...document.querySelectorAll(MARK)].find((m) => m.dataset.optree === id)
    if (!mark) throw new Error('今のページには、この文が見つかりません')
    mark.scrollIntoView({ block: 'center' })
    for (const m of document.querySelectorAll(MARK)) {
      if (m.dataset.optree === id) m.animate?.([{ outline: '3px solid #2563eb' }, { outline: '3px solid transparent' }], 1600)
    }
    return true
  }

  /** 読めるスタイルを1つにまとめる。ほかのサイトに置かれたものは、ブラウザが読ませない */
  function styles() {
    const from = (sheet) => {
      let rules
      try {
        rules = [...sheet.cssRules]
      } catch {
        return ''
      }
      const text = rules.map((r) => (r.styleSheet ? from(r.styleSheet) : r.cssText)).join('\n')
      return sheet.media?.mediaText ? `@media ${sheet.media.mediaText} {\n${text}\n}` : text
    }
    return [...document.styleSheets].filter((s) => !s.disabled).map(from).join('\n').replaceAll('</', '<\\/')
  }

  function picture(image) {
    if (!image.naturalWidth || image.naturalWidth * image.naturalHeight > 25e6) return null
    const canvas = document.createElement('canvas')
    canvas.width = image.naturalWidth
    canvas.height = image.naturalHeight
    const context = canvas.getContext('2d')
    const photo = canvas.width * canvas.height > 300_000
    if (photo) {
      context.fillStyle = '#fff'
      context.fillRect(0, 0, canvas.width, canvas.height)
    }
    try {
      context.drawImage(image, 0, 0)
      return photo ? canvas.toDataURL('image/jpeg', 0.85) : canvas.toDataURL('image/png')
    } catch {
      return null // ほかのサイトに置かれた画像
    }
  }

  function capture() {
    const root = document.documentElement
    const copy = root.cloneNode(true)
    const pairs = (selector) => {
      const copies = copy.querySelectorAll(selector)
      return [...root.querySelectorAll(selector)].map((original, i) => [original, copies[i]])
    }
    let room = 15e6
    for (const [original, image] of pairs('img')) {
      const { width, height } = original.getBoundingClientRect()
      const data = picture(original)
      for (const name of ['src', 'srcset', 'loading']) image.removeAttribute(name)
      if (!data || data.length > room) continue
      room -= data.length
      image.setAttribute('src', data)
      if (width && height) {
        image.setAttribute('width', Math.round(width))
        image.setAttribute('height', Math.round(height))
      }
    }
    for (const [original, link] of pairs('a[href]')) link.setAttribute('href', original.href)
    const css = styles()
    const drop = 'script,noscript,template,iframe,frame,object,embed,link,base,style,source,video,audio,canvas,meta:not([name="viewport"])'
    copy.querySelectorAll(drop).forEach((e) => e.remove())
    copy.querySelectorAll(MARK).forEach((m) => m.replaceWith(...m.childNodes))
    for (const element of [copy, ...copy.querySelectorAll('*')]) {
      for (const { name, value } of [...element.attributes]) {
        if (/^on|^(ping|action|formaction)$/i.test(name) || /^\s*javascript:/i.test(value)) element.removeAttribute(name)
      }
    }
    const style = document.createElement('style')
    style.textContent = css
    copy.querySelector('head')?.append(style)
    return { html: whole(copy.outerHTML), text: join(textNodes().map((n) => [n, n.data])) }
  }

  /** 長い1行だけがはみ出しているときは折り返し、それでも残る横幅の比を返す */
  function fit() {
    // 箱は枠に収まり、中の文字だけがはみ出していることもある
    const wide = (element) => {
      const { left, width } = element.getBoundingClientRect()
      return left + Math.max(width, element.scrollWidth) > window.innerWidth + 1
    }
    // 閉じ忘れたrubyの中では、文章が折り返されない(衆議院の議案本文など)
    for (const ruby of document.querySelectorAll('ruby:not(:has(rt))')) ruby.style.setProperty('display', 'inline', 'important')
    for (const element of document.querySelectorAll('p,li,td,th,dd,span,nobr,div')) {
      if (getComputedStyle(element).whiteSpace === 'nowrap' && wide(element)) element.style.setProperty('white-space', 'normal', 'important')
    }
    return window.innerWidth / Math.max(document.documentElement.scrollWidth, document.body.scrollWidth, 1)
  }

  watch()
  switch (op) {
    case 'fit': return fit()
    case 'selection': return selection()
    case 'text': return join(textNodes().map((n) => [n, n.data]))
    case 'capture': return capture()
    case 'paint': return paint(arg)
    case 'reveal': return reveal(arg)
  }
})
