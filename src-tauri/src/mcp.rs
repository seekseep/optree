//! チャットのClaudeに、画面と同じ操作を渡すMCPサーバー(標準入出力)。
//! アプリ自身を `optree --mcp <データフォルダ> <画面への連絡用フォルダ>` で起動して使う。

use crate::index::{Index, Query};
use crate::marks::{MARKS, Point};
use crate::store::{Result, Store};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

pub const UI_FILE: &str = "ui.json";

struct Server {
    store: Store,
    bridge: PathBuf,
}

fn text(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn choice(values: &[&str]) -> Value {
    json!({ "type": "string", "enum": values })
}

fn tool(name: &str, description: &str, read_only: bool, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "annotations": { "readOnlyHint": read_only, "destructiveHint": false, "openWorldHint": false },
        "inputSchema": { "type": "object", "properties": properties, "required": required, "additionalProperties": false }
    })
}

fn tools() -> Vec<Value> {
    let kinds = choice(&crate::store::KINDS);
    let levels = choice(&crate::store::RELIABILITIES);
    let ids = |d: &str| json!({ "type": "array", "items": { "type": "string" }, "description": d });
    vec![
        tool("search", "データ、情報源、トピックの文書、利用者の意見を検索する。textを空にすると絞り込みだけで一覧を返す", true,
            json!({ "text": text("探す言葉。空白で区切るとすべてを含むもの"), "topic": text("T001 など"), "kind": kinds,
                    "reliability": levels, "source": text("S01 など"), "limit": { "type": "integer" } }), &["text"]),
        tool("get_topic", "トピックの立場、根拠の番号、利用者の意見の履歴、ファイルの一覧を返す", true,
            json!({ "topic": text("T001 など") }), &["topic"]),
        tool("list_topics", "トピックの一覧を返す", true, json!({}), &[]),
        tool("get_data", "データ1件の全文と原本のURLを返す", true, json!({ "id": text("D001 など") }), &["id"]),
        tool("list_sources", "情報源の一覧を返す", true, json!({}), &[]),
        tool("show", "利用者の画面を切り替える。originalは、データの原本のページをアプリ内のブラウザで開く", true,
            json!({ "view": choice(&["home", "topic", "data", "sources", "opinion", "original"]),
                    "id": text("topicとopinionはT001など、dataとoriginalはD001など") }), &["view"]),
        tool("read_original", "原本の本文を、最後に残した魚拓から読む。長いページは分けて返すので、next が無くなるまで offset を変えて読む", true,
            json!({ "id": text("D001 など"), "offset": { "type": "integer", "minimum": 0 } }), &["id"]),
        tool("add_highlights", "原本の文に、ハイライトの候補を付ける。残すか消すかは利用者が画面で決める", false,
            json!({ "id": text("D001 など"), "kind": choice(&MARKS),
                    "points": { "type": "array", "minItems": 1, "maxItems": 20, "items": {
                        "type": "object", "required": ["quote", "note"], "additionalProperties": false,
                        "properties": { "quote": text("read_original で読んだ文を、一字も変えずに写したもの。1文か2文"),
                                        "note": text("なぜ気をつけるのか、何を確かめるとよいか(短く)") } } } }),
            &["id", "kind", "points"]),
        tool("add_data", "データを1件追加する。原本で確かめた内容だけを書く", false,
            json!({ "topic": text("T001 など"), "kind": kinds, "reliability": levels, "source": text("S01 など"),
                    "title": text("題名"), "body": text("内容(md)"), "date": text("発表や出来事の日"),
                    "url": text("原本のURL"), "note": text("読むときの注意") }),
            &["topic", "kind", "reliability", "source", "title", "body", "date", "url"]),
        tool("update_data", "データの種類や信頼度を直す", false,
            json!({ "id": text("D001 など"), "kind": kinds, "reliability": levels }), &["id"]),
        tool("add_source", "情報源を一覧に追加する", false,
            json!({ "name": text("名前"), "url": text("URL"), "provides": text("取れるデータ"),
                    "reliability": levels, "category": text("分類。既にあるものを優先する") }),
            &["name", "url", "provides", "reliability", "category"]),
        tool("add_topic", "トピックを追加する", false,
            json!({ "title": text("題名"), "slug": text("フォルダ名に添える英語。英小文字とハイフン。無くてもよい"), "priority": choice(&["高", "中", "低"]),
                    "next": text("次の動き"), "reason": text("利用者に関わる理由") }), &["title", "priority"]),
        tool("add_position", "トピックに、ある人や団体の立場を追加する。本人や団体の発表で確かめたものだけを書く", false,
            json!({ "topic": text("T001 など"), "holder": text("立場を取る人や団体"), "stance": text("考え方(短く)"),
                    "reason": text("主な理由"), "refs": ids("根拠のデータの番号") }), &["topic", "holder", "stance", "refs"]),
        tool("save_opinion", "利用者自身の意見を、新しい版として保存する。利用者が自分の言葉で述べ、文面を確かめたときだけ使う", false,
            json!({ "topic": text("T001 など"), "view": text("考え"), "reason": text("理由"), "doubt": text("迷っていること"),
                    "change": text("前回から変わったこと"), "refs": ids("根拠のデータの番号"), "next_review": text("次に見直す日(2026-01-31の形)") }),
            &["topic", "view"]),
    ]
}

fn parse<T: DeserializeOwned>(arguments: Value) -> Result<T> {
    serde_json::from_value(arguments).map_err(|e| format!("引数が正しくありません: {e}"))
}

fn field(arguments: &Value, key: &str) -> Result<String> {
    arguments[key].as_str().map(String::from).ok_or(format!("{key} が必要です"))
}

impl Server {
    fn call(&self, name: &str, arguments: Value) -> Result<Value> {
        let store = &self.store;
        Ok(match name {
            "search" => {
                let mut query: Query = parse(arguments)?;
                query.limit = Some(query.limit.unwrap_or(30));
                let snapshot = store.snapshot()?;
                let mut index = Index::open(None)?;
                index.rebuild(store, &snapshot)?;
                let hits = index.search(&query)?;
                let rows: Vec<Value> = hits
                    .iter()
                    .map(|hit| match snapshot.items.iter().find(|i| hit.target == "data" && i.id == hit.id) {
                        Some(i) => json!({ "target": "data", "id": i.id, "title": i.title, "topic": i.topic, "kind": i.kind,
                                           "reliability": i.reliability, "date": i.date, "source": i.source }),
                        None => json!(hit),
                    })
                    .collect();
                json!(rows)
            }
            "list_topics" => {
                let topics = store.snapshot()?.topics;
                json!(topics.iter().map(|t| json!({ "id": t.id, "title": t.title, "priority": t.priority,
                    "next": t.next, "status": t.status })).collect::<Vec<_>>())
            }
            "get_topic" => {
                let id = field(&arguments, "topic")?;
                let snapshot = store.snapshot()?;
                let topic = snapshot.topics.iter().find(|t| t.id == id).ok_or(format!("トピック {id} がありません"))?;
                let opinions: Vec<_> = snapshot.opinions.iter().filter(|o| o.topic == id).collect();
                json!({ "topic": topic, "opinions": opinions })
            }
            "get_data" => {
                let id = field(&arguments, "id")?;
                let snapshot = store.snapshot()?;
                let item = snapshot.items.iter().find(|i| i.id == id).ok_or(format!("データ {id} がありません"))?;
                let highlights: Vec<_> = snapshot.highlights.iter().filter(|h| h.item == id).collect();
                json!({ "data": item, "highlights": highlights })
            }
            "read_original" => {
                let offset = arguments["offset"].as_u64().unwrap_or(0) as usize;
                let (capture, body, next) = store.read_original(&field(&arguments, "id")?, offset)?;
                json!({ "url": capture.url, "captured": capture.date, "text": body, "next": next })
            }
            "add_highlights" => {
                let points: Vec<Point> = parse(arguments["points"].clone())?;
                let ids = store.propose_highlights(&field(&arguments, "id")?, &field(&arguments, "kind")?, &points)?;
                json!({ "added": ids })
            }
            "list_sources" => json!(store.snapshot()?.sources),
            "show" => {
                let view = field(&arguments, "view")?;
                let id = arguments["id"].as_str().unwrap_or_default();
                let snapshot = store.snapshot()?;
                let known = match view.as_str() {
                    "topic" | "opinion" => snapshot.topics.iter().any(|t| t.id == id),
                    "data" if id.is_empty() => true,
                    "data" => snapshot.items.iter().any(|i| i.id == id),
                    "original" => snapshot.items.iter().any(|i| i.id == id && !i.url.is_empty()),
                    _ => true,
                };
                if !known {
                    return Err(format!("{view} で開けるものがありません(id: {id})"));
                }
                let temp = self.bridge.join("ui.tmp");
                std::fs::write(&temp, json!({ "view": view, "id": id }).to_string())
                    .and_then(|_| std::fs::rename(&temp, self.bridge.join(UI_FILE)))
                    .map_err(|e| format!("画面へ伝えられません: {e}"))?;
                json!("画面を切り替えました")
            }
            "add_data" => json!({ "id": store.add_item(&parse(arguments)?)? }),
            "update_data" => {
                store.update_item(&field(&arguments, "id")?, &parse(arguments)?)?;
                json!("直しました")
            }
            "add_source" => json!({ "id": store.add_source(&parse(arguments)?)? }),
            "add_topic" => json!({ "id": store.add_topic(&parse(arguments)?)? }),
            "add_position" => {
                store.add_position(&parse(arguments)?)?;
                json!("追加しました")
            }
            "save_opinion" => json!({ "file": store.add_opinion(&parse(arguments)?)? }),
            _ => return Err(format!("知らない道具です: {name}")),
        })
    }

    fn handle(&self, message: &Value) -> Option<Value> {
        let id = message.get("id").filter(|id| !id.is_null())?;
        let params = &message["params"];
        let result = match message["method"].as_str().unwrap_or_default() {
            "initialize" => json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "optree", "version": env!("CARGO_PKG_VERSION") }
            }),
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let (body, failed) = match self.call(params["name"].as_str().unwrap_or_default(), params["arguments"].clone()) {
                    Ok(Value::String(s)) => (s, false),
                    Ok(value) => (value.to_string(), false),
                    Err(e) => (e, true),
                };
                json!({ "content": [{ "type": "text", "text": body }], "isError": failed })
            }
            method => {
                let error = json!({ "code": -32601, "message": format!("Method not found: {method}") });
                return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
            }
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }
}

pub fn run(root: &Path, bridge: &Path) -> Result<()> {
    let server = Server { store: Store::open(root)?, bridge: bridge.to_path_buf() };
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => server.handle(&message),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
        };
        if let Some(reply) = reply {
            writeln!(out, "{reply}").and_then(|_| out.flush()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
