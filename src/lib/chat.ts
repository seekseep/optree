import {
  client, methods, PROTOCOL_VERSION,
  type AnyMessage, type ClientConnection, type PermissionOption, type SessionUpdate, type ToolCallContent, type ToolCallUpdate,
} from '@agentclientprotocol/sdk'
import { ALWAYS_ASK, sessionOptions } from './session'

/** 読むだけの操作と画面の切り替えは、確認なしで通す。ハイライトとトピックの候補は、残すか選ぶかを画面で決めるので、これも通す */
const QUIET_TOOLS = new Set(
  ['Skill', ...['search', 'get', 'show', 'offer', 'read_original', 'add_highlights', 'get_profile', 'get_candidates', 'add_candidates'].map((n) => `mcp__optree__${n}`)],
)
/** 押せる返事。say は利用者の言葉として送り、run はアプリの中だけで動く */
export type Choice = { label: string; say?: string; run?: () => void }

export type Entry =
  | { type: 'optree'; id: string; text: string; choices: Choice[] }
  /** about は、どのノードの話として送ったか */
  | { type: 'user'; id: string; text: string; about?: string }
  | { type: 'agent' | 'thought' | 'notice'; id: string; text: string }
  | { type: 'tool'; id: string; title: string; tool: string; status: string; input: unknown; content: ToolCallContent[] }

export type Permission = {
  tool: string
  title: string
  input: unknown
  content: ToolCallContent[]
  options: PermissionOption[]
  answer: (optionId: string | null) => void
}

export type ChatState = {
  phase: 'idle' | 'starting' | 'ready' | 'working'
  /** 最後に依頼した時刻 */
  began: number
  entries: Entry[]
  permission: Permission | null
  loggedOut: boolean
  error: string | null
}

export type Transport = {
  start: (receive: (line: string) => void, exited: (error: string) => void) => Promise<{
    send: (line: string) => Promise<void>
    stop: () => Promise<void>
    cwd: string
    mcp: { command: string; args: string[] }
    /** 作業の手順(スキル)を入れたフォルダ */
    plugin: string
  }>
}

const EMPTY: ChatState = { phase: 'idle', began: 0, entries: [], permission: null, loggedOut: false, error: null }

const toolName = (call: { _meta?: unknown; name?: string | null }) => {
  const meta = call._meta as { claudeCode?: { toolName?: string } } | null | undefined
  return meta?.claudeCode?.toolName ?? call.name ?? ''
}

const message = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** ACPの会話1つ。画面はこの状態を読むだけにする */
export class Chat {
  state: ChatState = EMPTY
  private listeners = new Set<() => void>()
  private live: { connection: ClientConnection; session: string; stop: () => Promise<void> } | null = null
  private starting: Promise<void> | null = null
  private epoch = 0
  private count = 0
  /** まだClaudeに伝えていない、optreeと利用者のやり取り */
  private unheard: string[] = []
  /** 次に入力された言葉を、Claudeに送らずに受け取る */
  private listener: ((text: string) => void) | null = null
  /** いま話しているものと、文中の「@題名」の中身。依頼と一緒に送る */
  scene: (text: string) => { about?: string; lines: string[] } = () => ({ lines: [] })

  constructor(private transport: Transport) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => void this.listeners.delete(listener)
  }
  getState = () => this.state

  private set(patch: Partial<ChatState>) {
    this.state = { ...this.state, ...patch }
    this.listeners.forEach((l) => l())
  }

  private nextId = () => `e${++this.count}`

  private add(entry: Entry) {
    this.set({ entries: [...this.state.entries, entry], error: null })
  }

  /** optree自身が話す。Claudeにつなぐ前でも使える */
  say(text: string, choices: Choice[] = [], listener: ((text: string) => void) | null = null) {
    this.listener = listener
    this.unheard.push(`optree: ${text}`)
    this.add({ type: 'optree', id: this.nextId(), text, choices })
  }

  /** 会話の途中で変わったことを、次の依頼と一緒に伝える */
  tell(text: string) {
    if (this.live) this.unheard.push(text)
  }

  choose(choice: Choice) {
    if (this.state.phase === 'working' || this.state.phase === 'starting') return
    if (!choice.run) return void this.send(choice.say ?? choice.label)
    this.hear(choice.label)
    choice.run()
  }

  /** 入力欄から届いた言葉 */
  enter(text: string) {
    const listener = this.listener
    if (!listener) return void this.send(text)
    this.listener = null
    this.hear(text)
    listener(text)
  }

  private hear(text: string) {
    this.unheard.push(`利用者: ${text}`)
    this.add({ type: 'user', id: this.nextId(), text })
  }

  async send(text: string) {
    if (this.state.phase === 'working' || this.state.phase === 'starting') return
    this.listener = null
    const { about, lines } = this.scene(text)
    this.add({ type: 'user', id: this.nextId(), text, about })
    this.set({ began: Date.now() })
    const scene = [...lines, ...this.unheard].join('\n')
    const epoch = this.epoch
    try {
      if (!this.live) await (this.starting ??= this.start().finally(() => (this.starting = null)))
      const live = this.live
      if (!live || epoch !== this.epoch) return
      this.set({ phase: 'working' })
      this.unheard = []
      const { stopReason } = await live.connection.agent.request(methods.agent.session.prompt, {
        sessionId: live.session,
        prompt: [{ type: 'text', text: scene ? `<画面>\n${scene}\n</画面>\n\n${text}` : text }],
      })
      if (epoch !== this.epoch) return
      const reasons: Partial<Record<typeof stopReason, string>> = {
        cancelled: '止めました。',
        refusal: 'Claudeはこの依頼に答えませんでした。',
        max_tokens: '長さの上限に達したため、途中で終わりました。',
        max_turn_requests: '手順の上限に達したため、途中で終わりました。',
      }
      const notice = reasons[stopReason]
      if (notice) this.set({ entries: [...this.state.entries, { type: 'notice', id: this.nextId(), text: notice }] })
      this.set({ phase: 'ready', permission: null })
    } catch (error) {
      if (epoch === this.epoch) this.set({ phase: this.live ? 'ready' : 'idle', permission: null, error: message(error) })
    }
  }

  cancel() {
    if (!this.live) return
    this.state.permission?.answer(null)
    void this.live.connection.agent.notify(methods.agent.session.cancel, { sessionId: this.live.session })
  }

  async reset() {
    this.epoch++
    const live = this.live
    this.live = null
    this.unheard = []
    this.listener = null
    this.state.permission?.answer(null)
    this.set(EMPTY)
    live?.connection.close()
    await live?.stop()
  }

  private async start() {
    this.set({ phase: 'starting' })
    const epoch = this.epoch
    let push!: (message: AnyMessage) => void
    const readable = new ReadableStream<AnyMessage>({ start: (c) => { push = (m) => c.enqueue(m) } })
    let connection: ClientConnection | null = null
    let exitError: string | null = null
    const process = await this.transport.start(
      (line) => {
        try {
          push(JSON.parse(line))
        } catch {
          console.warn('ACPではない出力を読み飛ばしました', line)
        }
      },
      (error) => {
        exitError = `Claudeとの接続が終わりました。${error}`.trim()
        connection?.close(new Error(exitError))
        if (epoch !== this.epoch) return
        this.live = null
        this.set({ phase: 'idle', permission: null, error: exitError })
      },
    )
    const writable = new WritableStream<AnyMessage>({ write: (m) => process.send(JSON.stringify(m)) })
    connection = client({ name: 'optree' })
      .onRequest(methods.client.session.requestPermission, ({ params }) => this.askPermission(params.toolCall, params.options))
      .onNotification(methods.client.session.update, ({ params }) => {
        if (epoch === this.epoch) this.apply(params.update)
      })
      .onNotification(methods.client.auth.statusUpdate, ({ params }) => {
        if (epoch === this.epoch) this.set({ loggedOut: params.state === 'unauthenticated' })
      })
      .connect({ readable, writable })
    try {
      if (exitError) throw new Error(exitError)
      await connection.agent.request(methods.agent.initialize, {
        protocolVersion: PROTOCOL_VERSION,
        clientCapabilities: {},
        clientInfo: { name: 'optree', version: '0.1.0' },
      })
      const { sessionId } = await connection.agent.request(methods.agent.session.new, {
        cwd: process.cwd,
        mcpServers: [{ name: 'optree', env: [], ...process.mcp }],
        ...sessionOptions(process.cwd, process.plugin),
      })
      // 利用者がClaude Codeの設定で確認を省いていても、optreeでは確認する
      await connection.agent.request(methods.agent.session.setMode, { sessionId, modeId: 'default' })
      if (epoch !== this.epoch) throw new Error('会話を閉じました')
      this.live = { connection, session: sessionId, stop: process.stop }
    } catch (error) {
      connection.close()
      await process.stop()
      throw error
    }
  }

  private askPermission(call: ToolCallUpdate, options: PermissionOption[]) {
    const known = this.state.entries.find((e) => e.type === 'tool' && e.id === call.toolCallId)
    const entry = known?.type === 'tool' ? known : null
    const tool = toolName(call) || entry?.tool || ''
    const once = options.find((o) => o.kind === 'allow_once')
    if (QUIET_TOOLS.has(tool) && once) return { outcome: { outcome: 'selected' as const, optionId: once.optionId } }
    return new Promise<{ outcome: { outcome: 'cancelled' } | { outcome: 'selected'; optionId: string } }>((resolve) => {
      this.set({
        permission: {
          tool,
          title: call.title ?? entry?.title ?? tool,
          input: call.rawInput ?? entry?.input,
          content: call.content ?? entry?.content ?? [],
          options: ALWAYS_ASK.includes(tool) ? options.filter((o) => o.kind !== 'allow_always') : options,
          answer: (optionId) => {
            this.set({ permission: null })
            resolve({ outcome: optionId ? { outcome: 'selected', optionId } : { outcome: 'cancelled' } })
          },
        },
      })
    })
  }

  private apply(update: SessionUpdate) {
    const { entries } = this.state
    switch (update.sessionUpdate) {
      case 'agent_message_chunk':
      case 'agent_thought_chunk': {
        if (update.content.type !== 'text' || !update.content.text) return
        const type = update.sessionUpdate === 'agent_message_chunk' ? 'agent' : 'thought'
        const last = entries.at(-1)
        if (last?.type === type) {
          this.set({ entries: [...entries.slice(0, -1), { ...last, text: last.text + update.content.text }] })
        } else {
          this.set({ entries: [...entries, { type, id: this.nextId(), text: update.content.text }] })
        }
        return
      }
      case 'tool_call':
      case 'tool_call_update': {
        const old = entries.find((e) => e.type === 'tool' && e.id === update.toolCallId)
        const before = old?.type === 'tool' ? old : null
        const next: Entry = {
          type: 'tool',
          id: update.toolCallId,
          title: update.title ?? before?.title ?? '',
          tool: toolName(update) || before?.tool || '',
          status: update.status ?? before?.status ?? 'pending',
          input: update.rawInput ?? before?.input,
          content: update.content ?? before?.content ?? [],
        }
        this.set({ entries: before ? entries.map((e) => (e === before ? next : e)) : [...entries, next] })
        return
      }
    }
  }
}
