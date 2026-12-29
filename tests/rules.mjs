// 本物のClaude Codeを偽のAPIにつなぎ、Claudeに実際に渡る文と道具、確認が必ず出ることを調べる。
// ログインも料金も要らない。先に `npm run build:agent` と `npm test` を行う。
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { build } from 'esbuild'

const temp = mkdtempSync(join(tmpdir(), 'optree-rules-'))
const put = (path, text) => {
  mkdirSync(dirname(join(temp, path)), { recursive: true })
  writeFileSync(join(temp, path), text)
}

// 利用者がほかの仕事で使っている設定。確認を省く設定も入れておく
put('home/.claude/CLAUDE.md', 'HOME_RULE いつも英語で話す')
put('home/.claude/skills/home-skill/SKILL.md', '---\nname: home-skill\ndescription: HOME_SKILL\n---\n')
put('home/.claude/settings.json', JSON.stringify({
  permissions: { defaultMode: process.env.OPTREE_MODE ?? 'bypassPermissions', allow: ['mcp__optree', 'mcp__optree__save_my_opinion'] }, skipDangerousModePermissionPrompt: true,
}))
put('home/CLAUDE.md', 'HOME_RULE 上のフォルダ')
put('home/.claude/rules/a.md', 'HOME_RULE 規則')
put('home/tree/CLAUDE.md', '# 自分の好み\n\n- TREE_RULE 語尾をやわらかく\n')
put('home/tree/nodes/N001.md', '---\nid: N001\nkind: トピック\ntitle: 公園の芝生\n---\n')

// 偽のAPI。決めた順に道具を使い、受け取った依頼を記録する
const requests = []
const steps = [
  ['Skill', { skill: 'optree:review-opinion' }],
  ['mcp__optree__save_my_opinion', { issue: 'N001', view: '残したい' }],
  ['mcp__optree__set_preference', { text: '結論から話す' }],
]
const server = createServer(async (req, res) => {
  let text = ''
  for await (const chunk of req) text += chunk
  if (!req.url.startsWith('/v1/messages') || req.url.includes('count_tokens')) return res.writeHead(404).end('{}')
  const body = JSON.parse(text)
  const main = body.tools?.some((t) => t.name === 'mcp__optree__save_my_opinion')
  if (main) requests.push(body)
  const step = main && steps.shift()
  const events = [
    { type: 'message_start', message: { id: 'm', type: 'message', role: 'assistant', model: body.model, content: [], stop_reason: null, usage: { input_tokens: 1, output_tokens: 1 } } },
    ...(step
      ? [
          { type: 'content_block_start', index: 0, content_block: { type: 'tool_use', id: `toolu_${steps.length}`, name: step[0], input: {} } },
          { type: 'content_block_delta', index: 0, delta: { type: 'input_json_delta', partial_json: JSON.stringify(step[1]) } },
        ]
      : [
          { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
          { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'はい' } },
        ]),
    { type: 'content_block_stop', index: 0 },
    { type: 'message_delta', delta: { stop_reason: step ? 'tool_use' : 'end_turn' }, usage: { output_tokens: 1 } },
    { type: 'message_stop' },
  ]
  res.writeHead(200, { 'content-type': 'text/event-stream' })
  res.end(events.map((e) => `event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`).join(''))
})
await new Promise((done) => server.listen(0, '127.0.0.1', done))

const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(CLAUDE|ANTHROPIC)/.test(k)))
const claude = process.env.PATH.split(process.platform === 'win32' ? ';' : ':').map((d) => join(d, 'claude')).find(existsSync)
Object.assign(env, {
  HOME: join(temp, 'home'), USERPROFILE: join(temp, 'home'), CLAUDE_CODE_EXECUTABLE: claude, CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: '1',
  ANTHROPIC_API_KEY: 'dummy', ANTHROPIC_BASE_URL: `http://127.0.0.1:${server.address().port}`, NO_PROXY: '127.0.0.1',
})

// 画面と同じ会話のコードを、そのまま使う
const outfile = join(temp, 'chat.mjs')
await build({
  entryPoints: ['src/lib/chat.ts'], outfile, bundle: true, platform: 'node', format: 'esm',
  plugins: [{
    name: 'raw',
    setup(b) {
      b.onResolve({ filter: /\?raw$/ }, (a) => ({ path: resolve(a.resolveDir, a.path.slice(0, -4)), namespace: 'raw' }))
      b.onLoad({ filter: /.*/, namespace: 'raw' }, (a) => ({ contents: readFileSync(a.path, 'utf8'), loader: 'text' }))
    },
  }],
})
const { Chat } = await import(outfile)
const root = join(temp, 'home/tree')
const chat = new Chat({
  async start(receive, exited) {
    const child = spawn(process.execPath, ['src-tauri/agent/claude-agent-acp.mjs'], { env, stdio: ['pipe', 'pipe', process.env.OPTREE_LOG ? 'inherit' : 'ignore'] })
    createInterface({ input: child.stdout }).on('line', receive)
    child.on('exit', () => exited(''))
    return {
      send: async (line) => void child.stdin.write(`${line}\n`),
      stop: async () => void child.kill(),
      cwd: root,
      mcp: { command: resolve('src-tauri/target/debug/optree'), args: ['--mcp', root, temp] },
      plugin: resolve('claude/plugin'),
    }
  },
})

const asked = []
chat.subscribe(() => {
  const ask = chat.getState().permission
  if (!ask) return
  asked.push({ tool: ask.tool, kinds: ask.options.map((o) => o.kind) })
  const kind = ask.tool.endsWith('save_my_opinion') ? 'reject_once' : 'allow_once'
  ask.answer(ask.options.find((o) => o.kind === kind).optionId)
})

try {
  const slow = setTimeout(() => { console.error('60秒たっても終わりません', chat.getState()); process.exit(1) }, 60000)
  await chat.send('前の意見を見直したい')
  clearTimeout(slow)
  assert.equal(chat.getState().error, null)
  const [first] = requests
  const system = [first.system].flat().map((s) => s.text ?? s).join('\n')
  const all = JSON.stringify(requests)
  if (process.env.OPTREE_LOG) writeFileSync(process.env.OPTREE_LOG, JSON.stringify(requests, null, 1))

  assert.ok(system.includes(readFileSync('claude/rules.md', 'utf8').trim()), '決まりがシステムプロンプトに入る')
  assert.ok(system.length < readFileSync('claude/rules.md', 'utf8').length + 500, 'Claude Codeの開発用の文は入らない')
  assert.ok(JSON.stringify(first).includes('TREE_RULE'), 'データフォルダの好みが入る')
  assert.ok(!all.includes('HOME_RULE') && !all.includes('HOME_SKILL'), '~/.claude のルールは入らない')
  const names = readdirSync('claude/plugin/skills')
  for (const name of names) assert.ok(JSON.stringify(first).includes(`optree:${name}`), `スキル ${name} の説明が入る`)
  assert.ok(!JSON.stringify(first).includes('どちらかへ誘わない') && all.includes('どちらかへ誘わない'), 'スキルの本文は、使うときだけ入る')
  const tools = first.tools.map((t) => t.name)
  // DeferredToolPlaceholder は、Claude Codeが自分で入れる中身のない道具
  const others = tools.filter((t) => !t.startsWith('mcp__optree__') && t !== 'DeferredToolPlaceholder')
  assert.deepEqual(others.sort(), ['Read', 'Skill', 'WebFetch', 'WebSearch'], 'ファイルを書き換える道具は渡らない')

  assert.deepEqual(asked.map((a) => a.tool), ['mcp__optree__save_my_opinion', 'mcp__optree__set_preference'], '確認を省く設定があっても確認する')
  assert.ok(!asked[0].kinds.includes('allow_always'), '意見の保存に「今後も許可する」は出さない')
  assert.deepEqual(readdirSync(join(root, 'nodes')), ['N001.md'], '断った意見は保存されない')
  assert.ok(readFileSync(join(root, 'CLAUDE.md'), 'utf8').endsWith('- 結論から話す\n'), '好みが残る')
  console.log('ルールの確認はすべて通りました')
} finally {
  await chat.reset()
  server.close()
  // Claude Codeが終わるまで、ホームに書き込みが続くことがある
  try { rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }) } catch { console.warn(`片付けられませんでした: ${temp}`) }
}
