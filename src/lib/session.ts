import type { NewSessionRequest } from '@agentclientprotocol/sdk'
import RULES from '../../claude/rules.md?raw'

/** 自分の意見とプロフィールは、毎回必ず利用者が文面を見てから保存する */
export const ALWAYS_ASK = ['mcp__optree__save_my_opinion', 'mcp__optree__save_profile']

/** claude/plugin/skills の手順 */
const SKILLS = ['find-topic', 'start-topic', 'find-issues', 'gather-opinions', 'grow-topic', 'review-opinion', 'check-original']

/** Claude Codeは、データフォルダより上のフォルダとホームのCLAUDE.mdも読む。それを外す書き方 */
function outside(root: string) {
  const parts = root.replaceAll('\\', '/').split('/')
  const parents = parts.slice(0, -1).map((_, i) => parts.slice(0, i + 1).join('/'))
  return ['**/.claude/**', ...parents.flatMap((dir) => [`${dir}/CLAUDE.md`, `${dir}/CLAUDE.local.md`])]
}

/**
 * Claudeとの会話を始めるときの設定。ルールの置き場所の決め方は claude/README.md にある。
 * 文章で頼むだけでは足りないことは、ここで使える道具と確認を絞って守る
 */
export const sessionOptions = (root: string, plugin: string): Pick<NewSessionRequest, 'systemPrompt' | '_meta'> => ({
  systemPrompt: { mode: 'override', content: [{ type: 'text', text: RULES }] },
  _meta: {
    claudeCode: {
      options: {
        // 利用者がほかの仕事で使うClaude Codeの設定(~/.claude)と接続先は混ぜない。データフォルダのCLAUDE.mdだけを読む
        settingSources: ['project', 'local'],
        strictMcpConfig: true,
        plugins: [{ type: 'local', path: plugin }],
        skills: SKILLS.map((name) => `optree:${name}`),
        // ファイルの書き換えとコマンドは渡さない。データは必ずoptreeの道具を通す
        tools: ['Read', 'WebSearch', 'WebFetch', 'Skill'],
        allowDangerouslySkipPermissions: false,
        settings: {
          claudeMdExcludes: outside(root),
          // 好みはCLAUDE.mdに残し、見えない場所には覚えさせない
          autoMemoryEnabled: false,
          permissions: { ask: ALWAYS_ASK, disableBypassPermissionsMode: 'disable', disableAutoMode: 'disable' },
        },
      },
    },
  },
})
