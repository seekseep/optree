// ACPアダプターを1つのファイルにまとめ、アプリに同梱できる形にする。
// Claude Code本体は含めない。利用者のPCに入っているものを使う。
import { build } from 'esbuild'

await build({
  entryPoints: ['node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js'],
  outfile: 'src-tauri/agent/claude-agent-acp.mjs',
  bundle: true,
  platform: 'node',
  format: 'esm',
  target: 'node22',
  logLevel: 'warning',
  banner: {
    js: "import { createRequire as __createRequire } from 'node:module'; const require = __createRequire(import.meta.url);",
  },
})
