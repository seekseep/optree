/** optreeのロゴ。案と形はChatGPT(2026-12-28)。アプリのアイコンは src-tauri/icons/icon.svg */
export function Logo({ className }: { className?: string }) {
  return (
    <svg viewBox="96 100 832 832" className={className} aria-hidden fill="none" stroke="currentColor" strokeWidth={48} strokeLinecap="round" strokeLinejoin="round">
      <circle cx="512" cy="252" r="120" />
      <path d="M512 372V724M512 470L252 616L224 660M512 470L772 616L800 660" />
      <circle cx="224" cy="748" r="88" />
      <circle cx="512" cy="812" r="88" />
      <circle cx="800" cy="748" r="88" />
    </svg>
  )
}
