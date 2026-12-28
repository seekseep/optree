import { openUrl } from '@tauri-apps/plugin-opener'
import DOMPurify from 'dompurify'
import { marked } from 'marked'
import { useContext, useMemo, type MouseEvent } from 'react'
import { UiContext } from '@/lib/ui'

/** mdを表示する。中身は外から集めた文章を含むので、必ず無害化してから入れる */
export function Markdown({ text, className = '' }: { text: string; className?: string }) {
  // データフォルダを開く前の案内にも使う
  const ui = useContext(UiContext)
  const html = useMemo(
    () => DOMPurify.sanitize(marked.parse(text, { async: false, gfm: true }), {
      FORBID_TAGS: ['img', 'style', 'form', 'input', 'video', 'audio', 'svg', 'math'],
      FORBID_ATTR: ['style', 'id', 'class'],
    }),
    [text],
  )

  const onClick = (event: MouseEvent) => {
    const link = (event.target as Element).closest('a')
    if (!link) return
    event.preventDefault()
    const href = link.getAttribute('href') ?? ''
    const node = href.match(/(N\d{3,})\.md$/)
    if (/^https?:/.test(href)) void openUrl(href)
    else if (node) ui?.go({ name: 'node', id: node[1] })
  }

  return <div className={`md ${className}`} onClick={onClick} dangerouslySetInnerHTML={{ __html: html }} />
}
