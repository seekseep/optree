import { listen } from '@tauri-apps/api/event'
import { api } from './api'
import type { Transport } from './chat'

type Payload = { generation: number; text: string }

export const tauriTransport: Transport = {
  async start(receive, exited) {
    // 起動の返事より先に届いた分も落とさないよう、番号が分かるまでためておく
    let generation: number | null = null
    const early: (() => void)[] = []
    const on = (handler: (text: string) => void) => (event: { payload: Payload }) => {
      const run = () => event.payload.generation === generation && handler(event.payload.text)
      if (generation === null) early.push(run)
      else run()
    }
    const stopMessages = await listen('agent-message', on(receive))
    const stopExit = await listen('agent-exit', on((error) => { unlisten(); exited(error) }))
    const unlisten = () => { stopMessages(); stopExit() }
    try {
      const started = await api.agentStart()
      generation = started.generation
      early.forEach((run) => run())
      // 書く順番を守るため、前の1行を送り終えてから次を送る
      let queue = Promise.resolve()
      return {
        cwd: started.cwd,
        mcp: started.mcp,
        plugin: started.plugin,
        send: (line) => (queue = queue.catch(() => {}).then(() => api.agentSend(started.generation, line))),
        stop: async () => { unlisten(); await api.agentStop() },
      }
    } catch (error) {
      unlisten()
      throw error
    }
  },
}
