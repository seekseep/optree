# optree

my opinion tree. 1つのことから枝葉を広げて知り、時間をかけて自分の意見を育てるデスクトップアプリ。

- 自分の目で見る: 原本のページをアプリの中で開き、大事な文と注意したい文に印を付け、確かめた日と魚拓を残す
- 継続して見る: 意見は日付ごとの版として残し、見直す日を決める
- 他の立場を知る: 立場と根拠を枝として並べ、まだ見ていない立場を示す

画面でできる操作は、Claudeとの対話でもできる。意見を決めるのは利用者で、Claudeは材料と問いを出す。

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
sources/README.md        情報源の一覧
data/D001.md             集めたデータ。1件1ファイル
topics/T001-.../         トピックごとの立場、事実と感情、歴史と文化、数値
opinions/T001/日付.md    自分の意見。版ごとに1ファイル
highlights/D001.md       原本に付けたハイライト。種類、選んだ文、前後の文字、メモ
snapshots/D001/          魚拓。残したときのページの写し(html)と本文(txt)
screenshots/             原本の画像
```

検索用のSQLiteはアプリのデータ領域に作る。消してもmdファイルから作り直せる。

バックアップは非公開のGitHubリポジトリに送る。公開のリポジトリには送らない。フォルダにすでにあるGitの設定は変えず、`optree` ブランチを使う。

## 構成

```
src/                     画面(React、shadcn/ui)
src/lib/chat.ts          ACPのクライアント。Claudeへの指示と許可の扱い
src-tauri/src/store.rs   mdファイルの読み書き。画面とClaudeの両方がここを通る
src-tauri/src/marks.rs   ハイライトと魚拓の保存
src-tauri/src/index.rs   検索(SQLite FTS5。2文字ずつに分けて日本語を探す)
src-tauri/src/mcp.rs     Claudeに渡す道具(MCP)
src-tauri/src/agent.rs   ACPアダプターの起動
src-tauri/src/browser.rs 原本を見るブラウザ
src-tauri/src/page.js    原本のページの中で文を選び、印を描き、写しを作る処理
src-tauri/src/backup.rs  GitHubへのバックアップと復元
```

アプリは `claude-agent-acp` を起動し、`claude-agent-acp` がPCのClaude Codeを使う。Claude Codeはアプリ自身を `optree --mcp` として起動し、データの読み書きと画面の切り替えを行う。

## ハイライトと魚拓

- 原本の文を選び、「大事」か「注意」を押すと印が付く。最初に付けたときと、ページの本文が変わっていたときに、魚拓を自動で残す。前の魚拓は消さない。
- Claudeに注意点を探してもらうと、理由を添えた候補が付く。魚拓に無い文は受け付けない。残すか消すかは利用者が決める。探す観点は `src/lib/chat.ts` に書き、どの立場の資料にも同じものを使う。
- ほかのサイトに置かれた画像とスタイル、背景の画像、動画は魚拓に入らない。PDFにはまだ対応していない。

## 安全のための決まり

- 原本のページからは、アプリの機能を呼べない(`src-tauri/capabilities/main.json` は `main` だけを許す)。
- 魚拓からはスクリプトを取り除き、開くときもスクリプトと外への通信を止める。
- 印は原本のページの中に描くので、そのページのスクリプトからは印を付けた文が見える。メモはページに渡さない。
- 読み取り、画面の切り替え、ハイライトの候補以外は、Claudeが行う前に利用者へ確認する。意見の保存は毎回確認する。
- アプリはClaudeのログイン情報を読まない。ログインはClaude Codeが管理する。
- データフォルダに `.claude/settings.json` があると、Claude Codeがその設定を使う。他の人から受け取ったフォルダは、中身を確かめてから開く。

アプリを広く配る場合、Claudeのログインを自分の製品の機能として提供するにはAnthropicの承認が必要になる。配布の前に最新の規約を確認し、APIキーでの利用に対応する。

## 確かめる

```sh
npm test
OPTREE_REAL=/path/to/data npm test   # 手元のデータフォルダでも確かめる
```

Claudeにログインせずに画面とMCPのつながりを確かめるには、`npm run build:agent` の後で `tests/fake-agent.mjs` を `src-tauri/agent/claude-agent-acp.mjs` に上書きして起動する。チャットに `["show", {"view": "original", "id": "D001"}]` のように道具の名前と入力を書くと、そのまま実行する。
