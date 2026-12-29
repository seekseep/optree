import { TreeDeciduousIcon } from 'lucide-react'

/** optreeのロゴ。アプリのアイコン src-tauri/icons/icon.svg も同じ絵 */
export function Logo({ className }: { className?: string }) {
  return <TreeDeciduousIcon className={className} aria-hidden />
}
