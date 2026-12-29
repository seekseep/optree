# optree

my opinion tree. 1つのことから枝葉を広げて知り、時間をかけて自分の意見を育てるデスクトップアプリ。

- 自分の目で見る: 原本のページをアプリの中で開き、大事な文と注意したい文に印を付け、確かめた日とスナップショットを残す
- 継続して見る: 意見は日付ごとの版として残し、見直す日を決める
- 他の立場を知る: 争点ごとに意見と根拠を枝として並べ、まだ見ていない意見を示す

画面は左から、メニュー、チャット、メイン(ツリー、ライブラリ、ノードの中身)の3つ。調べる、加える、直すはチャットでClaudeに頼み、メインで見て確かめる。はじめての案内も、チャットでoptreeから話しかける。意見を決めるのは利用者で、Claudeは材料と問いを出す。

## 動かす

必要なもの

- [Rust](https://rustup.rs/) 1.92以上
- [Node.js](https://nodejs.org/) 22.12以上
- [Claude Code](https://code.claude.com/docs/en/setup) 2.1.327以上(先に `claude` でログインしておく)
- Git(GitHubへのバックアップを使う場合)
- Mac: Xcode Command Line Tools。Windows: Microsoft C++ Build Tools

```sh
npm install
npm run app
```

配布用のファイルは `npm run tauri -- build` で作る。GitHub Actionsの `build` を手動で動かすと、Mac版とWindows版ができる。

配布用のアプリでも、使う人のPCに Node.js と Claude Code が必要。

## データ

利用者のデータはこのリポジトリに入れない。アプリで選んだフォルダに md ファイルと画像で保管する。

```
nodes/N001.md            ノード。1つのことを1ファイルに書く
highlights/N001.md       原本に付けたハイライト。種類、選んだ文、前後の文字、メモ
snapshots/N001/          スナップショット。残したときのページの写し(html)と本文(txt)
screenshots/             原本の画像
CLAUDE.md                Claudeへの好み。話し方や長さなど
profile.md               投票できる所や年齢など。トピックの候補を選ぶときだけ使う
candidates.md            公式の一覧から集めたトピックの候補
trash/                   消したノード
```

ノードには6つの種類がある。トピック、争点、意見、根拠、情報源の順につながり、意見には発言者が付く。

- トピック、発言者、根拠、情報源: いくつの場所からでも参照できる
- 争点: 人によって答えが分かれている問い。1つのトピックに固定し、ほかの場所からは参照できない
- 意見: 争点への、だれかの答え。1つの争点に固定する。だれの意見かは、発言者(人や団体)を1つだけ参照して示す。自分の意見も同じ種類で、発言者の代わりに `who: 自分` と書く。全体への賛否は「全体としてどうするか」という争点に入れる

参照は、指す側のファイルの前書きに番号で書く。書き方は `src-tauri/template/nodes.md` にある。

ノードにする前の形(`data`、`topics`、`sources`、`opinions`)のフォルダを開くと、`nodes` に写しを作る。元のファイルは変えない。前の種類(立場、自分の意見、情報)があるフォルダや、発言者のノードが無いフォルダを開くと、いまの形に直し、前のファイルを `nodes-before-opinions` に残す。

検索用のSQLiteはアプリのデータ領域に作る。消してもmdファイルから作り直せる。

バックアップは非公開のGitHubリポジトリに送る。公開のリポジトリには送らない。`profile.md` と `candidates.md` は、非公開のリポジトリにも送らない。フォルダにすでにあるGitの設定は変えず、`optree` ブランチを使う。

## 構成

```
src/                     画面(React、shadcn/ui)
claude/                  Claudeのルール。いつも守る決まり(rules.md)と、作業の手順(スキル)
src/lib/session.ts       Claudeに渡すルール、道具、設定
src/lib/chat.ts          ACPのクライアント。会話の進み方と許可の扱い
src/lib/guide.ts         optreeからの話しかけ。フォルダ選び、はじめての案内、続きの声かけ
src/lib/graph.ts         ノードのつながりを引く
src-tauri/src/store.rs   mdファイルの読み書き。画面とClaudeの両方がここを通る
src-tauri/src/preferences.rs 利用者の好み(データフォルダのCLAUDE.md)とプロフィール(profile.md)
src-tauri/src/candidates.rs トピックの候補
src-tauri/src/legacy.rs  前の形のデータをノードに写す
src-tauri/src/marks.rs   ハイライトとスナップショットの保存
src-tauri/src/index.rs   検索(SQLite FTS5。2文字ずつに分けて日本語を探す)
src-tauri/src/mcp.rs     Claudeに渡す道具(MCP)
src-tauri/src/agent.rs   ACPアダプターの起動
src-tauri/src/browser.rs 原本を見るブラウザ
src-tauri/src/page.js    原本のページの中で文を選び、印を描き、写しを作る処理
src-tauri/src/backup.rs  GitHubへのバックアップと復元
```

アプリは `claude-agent-acp` を起動し、`claude-agent-acp` がPCのClaude Codeを使う。Claude Codeはアプリ自身を `optree --mcp` として起動し、データの読み書きと画面の切り替えを行う。

## Claudeのルール

決まり、作業の手順、利用者の好み、必ず止めたいことを、別の場所に分けて置く。どこに何を書くかは [claude/README.md](claude/README.md) にある。

## ハイライトとスナップショット

- 原本の文を選び、「大事」か「注意」を押すと印が付く。最初に付けたときと、ページの本文が変わっていたときに、スナップショットを自動で残す。前のスナップショットは消さない。
- Claudeに注意点を探してもらうと、理由を添えた候補が付く。スナップショットに無い文は受け付けない。残すか消すかは利用者が決める。探す観点は `claude/plugin/skills/check-original/SKILL.md` に書き、だれの資料にも同じものを使う。
- ほかのサイトに置かれた画像とスタイル、背景の画像、動画はスナップショットに入らない。PDFにはまだ対応していない。

## 安全のための決まり

- 原本のページからは、アプリの機能を呼べない(`src-tauri/capabilities/main.json` は `main` だけを許す)。
- スナップショットからはスクリプトを取り除き、開くときもスクリプトと外への通信を止める。
- 印は原本のページの中に描くので、そのページのスクリプトからは印を付けた文が見える。メモはページに渡さない。
- 読み取り、画面の切り替え、答えのボタン、ハイライトとトピックの候補以外は、Claudeが行う前に利用者へ確認する。自分の意見とプロフィールの保存は毎回確認する。
- Claudeには、ファイルの書き換えとコマンドの道具を渡さない。データの読み書きはoptreeの道具だけで行う。
- 利用者がほかの仕事で使うClaude Codeの設定(`~/.claude` のルール、スキル、許可、接続先)は、optreeの会話では使わない。
- アプリはClaudeのログイン情報を読まない。ログインはClaude Codeが管理する。
- データフォルダに `.claude/settings.json` があると、Claude Codeがその設定を使う。他の人から受け取ったフォルダは、中身を確かめてから開く。

アプリを広く配る場合、Claudeのログインを自分の製品の機能として提供するにはAnthropicの承認が必要になる。配布の前に最新の規約を確認し、APIキーでの利用に対応する。

## 確かめる

```sh
npm test
OPTREE_REAL=/path/to/data npm test   # 手元のデータフォルダでも確かめる
npm run test:rules                   # Claudeに渡るルールと、確認が必ず出ることを確かめる(先に npm run build:agent と npm test)
```

Claudeにログインせずに画面とMCPのつながりを確かめるには、`npm run build:agent` の後で `tests/fake-agent.mjs` を `src-tauri/agent/claude-agent-acp.mjs` に上書きして起動する。チャットに `["show", {"view": "original", "id": "N001"}]` のように道具の名前と入力を書くと、そのまま実行する。
