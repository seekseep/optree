// Claudeの代わりをする見本のACPエージェント。画面とMCPのつながりを、ログインなしで確かめるために使う。
import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'

const waiting = new Map()
let count = 0
let mcp

const write = (stream, message) => stream.write(JSON.stringify({ jsonrpc: '2.0', ...message }) + '\n')
const request = (stream, method, params) =>
  new Promise((resolve) => {
    const id = `f${++count}`
    waiting.set(id, resolve)
    write(stream, { id, method, params })
  })
const listen = (stream, handle) =>
  createInterface({ input: stream }).on('line', (line) => {
    const message = JSON.parse(line)
    if (message.method) handle?.(message)
    else waiting.get(message.id)?.(message.result ?? message.error)
  })

const update = (sessionId, body) => write(process.stdout, { method: 'session/update', params: { sessionId, update: body } })
const say = (sessionId, text) => update(sessionId, { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } })

async function useTool(sessionId, name, input) {
  const toolCallId = `t${++count}`
  const _meta = { claudeCode: { toolName: `mcp__optree__${name}` } }
  update(sessionId, { sessionUpdate: 'tool_call', toolCallId, title: name, status: 'pending', rawInput: input, _meta })
  const { outcome } = await request(process.stdout, 'session/request_permission', {
    sessionId,
    toolCall: { toolCallId, title: name, rawInput: input, _meta },
    options: [
      { optionId: 'always', name: 'Always', kind: 'allow_always' },
      { optionId: 'yes', name: 'Allow', kind: 'allow_once' },
      { optionId: 'no', name: 'Reject', kind: 'reject_once' },
    ],
  })
  const allowed = outcome.outcome === 'selected' && outcome.optionId !== 'no'
  const result = allowed ? await request(mcp.stdin, 'tools/call', { name, arguments: input }) : null
  update(sessionId, { sessionUpdate: 'tool_call_update', toolCallId, status: result && !result.isError ? 'completed' : 'failed' })
  return result ? result.content[0].text : '断られました'
}

const handlers = {
  initialize: ({ protocolVersion }) => ({ protocolVersion, agentCapabilities: {}, authMethods: [] }),
  'session/new': async ({ mcpServers: [server] }) => {
    mcp = spawn(server.command, server.args, { stdio: ['pipe', 'pipe', 'inherit'] })
    listen(mcp.stdout)
    await request(mcp.stdin, 'initialize', { protocolVersion: '2025-06-18' })
    return { sessionId: 's1' }
  },
  'session/set_mode': () => ({}),
  'session/prompt': async ({ sessionId, prompt }) => {
    const [name, input] = JSON.parse(prompt[0].text.replace(/^<画面>[\s\S]*?<\/画面>\s*/, ''))
    const result = await useTool(sessionId, name, input)
    say(sessionId, `**結果** ${result.slice(0, 200)}`)
    return { stopReason: 'end_turn' }
  },
}

listen(process.stdin, async ({ id, method, params }) => {
  if (id === undefined) return
  try {
    write(process.stdout, { id, result: await handlers[method](params) })
  } catch (error) {
    write(process.stdout, { id, error: { code: -32603, message: String(error) } })
  }
})
process.stdin.on('close', () => {
  mcp?.stdin.end()
  process.exit(0)
})
