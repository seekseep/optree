import { openUrl } from '@tauri-apps/plugin-opener'
import DOMPurify from 'dompurify'
import { marked } from 'marked'
import { useMemo, type MouseEvent } from 'react'
import { useUi } from '@/lib/ui'

/** mdを表示する。中身は外から集めた文章を含むので、必ず無害化してから入れる */
export function Markdown({ text, className = '' }: { text: string; className?: string }) {
  const { go } = useUi()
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
    const data = href.match(/(D\d{2,})\.md$/)
    const topic = href.match(/(T\d{2,})[^/]*\/([\w-]+\.md)$/)
    if (/^https?:/.test(href)) void openUrl(href)
    else if (data) go({ name: 'data', id: data[1] })
    else if (topic) go({ name: 'topic', id: topic[1], tab: topic[2] })
    else if (/sources\/README\.md$/.test(href)) go({ name: 'sources' })
  }

  return <div className={`md ${className}`} onClick={onClick} dangerouslySetInnerHTML={{ __html: html }} />
}
