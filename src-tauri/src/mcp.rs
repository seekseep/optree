//! チャットのClaudeに、画面と同じ操作を渡すMCPサーバー(標準入出力)。
//! アプリ自身を `optree --mcp <データフォルダ> <画面への連絡用フォルダ>` で起動して使う。

use crate::candidates::Candidate;
use crate::index::{Index, Query};
use crate::marks::{MARKS, Point};
use crate::store::*;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeMap;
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
    let kinds = choice(&KINDS);
    let types = choice(&TYPES);
    let levels = choice(&RELIABILITIES);
    let ids = |d: &str| json!({ "type": "array", "items": { "type": "string" }, "description": d });
    vec![
        tool("search", "ノード(トピック、争点、意見、発言者、根拠、情報源)を検索する。textを空にすると絞り込みだけで一覧を返す", true,
            json!({ "text": text("探す言葉。空白で区切るとすべてを含むもの"), "kind": kinds, "type": types, "reliability": levels,
                    "near": text("このノードと直接つながるものだけにする。N001 など"), "limit": { "type": "integer" } }), &["text"]),
        tool("get", "ノード1件の全文、参照しているノード、参照されているノード、ハイライトを返す", true,
            json!({ "id": text("N001 など") }), &["id"]),
        tool("show", "利用者のメインの画面に開く。homeは全体のツリー、libraryは情報源の一覧、profileは利用者のプロフィール、candidatesはトピックの候補、treeはそのノードから先のツリー、nodeはノードの中身、originalは根拠の原本のページ", true,
            json!({ "view": choice(&["home", "library", "profile", "candidates", "tree", "node", "original"]),
                    "id": text("treeとnodeは任意のノード、originalは根拠の番号") }), &["view"]),
        tool("offer", "直前の問いかけへの答えの候補を、押せるボタンで出す。利用者は文章でも答えられる。返事は次の発言で届くので、出したら話を終える", true,
            json!({ "options": { "type": "array", "minItems": 2, "maxItems": 5, "items": { "type": "string" },
                                 "description": "利用者がそのまま言える短い言葉。賛否を誘わない" } }), &["options"]),
        tool("read_original", "原本の本文を、最後に残したスナップショットから読む。長いページは分けて返すので、next が無くなるまで offset を変えて読む", true,
            json!({ "id": text("根拠の番号"), "offset": { "type": "integer", "minimum": 0 } }), &["id"]),
        tool("add_highlights", "原本の文に、ハイライトの候補を付ける。残すか消すかは利用者が画面で決める", false,
            json!({ "id": text("根拠の番号"), "kind": choice(&MARKS),
                    "points": { "type": "array", "minItems": 1, "maxItems": 20, "items": {
                        "type": "object", "required": ["quote", "note"], "additionalProperties": false,
                        "properties": { "quote": text("read_original で読んだ文を、一字も変えずに写したもの。1文か2文"),
                                        "note": text("なぜ気をつけるのか、何を確かめるとよいか(短く)") } } } }),
            &["id", "kind", "points"]),
        tool("get_profile", "利用者のプロフィール(住民票のある場所、年齢など)を読む。トピックの候補を選ぶときだけ使う", true, json!({}), &[]),
        tool("save_profile", "利用者が答えたプロフィールを、このPCの profile.md に残す。渡した項目だけを書き換え、空にすると消す。賛否の推測には使わない", false,
            json!({ "area": text("住民票のある場所。都道府県と市区町村まで"), "age": text("年齢か年代"), "gender": text("性別。利用者の言葉のまま"),
                    "family": text("家族構成"), "work": text("働き方") }), &[]),
        tool("get_candidates", "いま並んでいるトピックの候補を読む。新たに探す前に見て、同じものを足さないようにする", true, json!({}), &[]),
        tool("add_candidates", "集めたトピックの候補を、メインの画面の一覧に足す。前の候補は残り、同じ題名のものは新しい内容に直る。次の日付が近い順に並ぶ", false,
            json!({ "replace": { "type": "boolean", "description": "前の候補をすべて消して置き換えるなら true。利用者がそう頼んだときだけ" },
                    "items": { "type": "array", "minItems": 1, "maxItems": 60, "items": {
                "type": "object", "required": ["title", "decides", "place", "url"], "additionalProperties": false,
                "properties": { "title": text("普通の言葉に直した題名"), "official": text("役所や議会の元の題名"),
                                "decides": text("何が決まるか(1行)"), "place": text("決める所。国、北海道、札幌市 など"),
                                "stage": text("いまの段階。意見募集中、審議中 など"), "date": text("次の日付(2026-01-31の形)。分からなければ書かない"),
                                "reason": text("この人に見せる理由。関係が薄いものは「関わりは薄いが、いま決まろうとしている」のように書く"),
                                "picked": { "type": "boolean", "description": "はじめに見せる4つほどに入れるなら true" },
                                "url": text("見つけた元のページ。公式のページがあれば、それを優先する") } } } }), &["items"]),
        tool("add_topic", "トピックを加える", false,
            json!({ "title": text("題名"), "body": text("何が決まろうとしているか、わかっていることや疑問(md)。利用者の個人の事情は書かない"),
                    "next": text("次の動き") }), &["title"]),
        tool("add_issue", "トピックに、人によって答えが分かれている問い(争点)を加える", false,
            json!({ "topic": text("トピックの番号"), "title": text("だれでも同じように答えられる、短い問い"),
                    "body": text("何がどう分かれているか(md)"), "refs": ids("割れていると分かる根拠の番号") }), &["topic", "title"]),
        tool("add_source", "情報源を加える", false,
            json!({ "title": text("名前"), "url": text("URL"), "provides": text("取れる情報"),
                    "reliability": levels, "category": text("分類。既にあるものを優先する") }),
            &["title", "url", "provides", "reliability", "category"]),
        tool("add_basis", "根拠になる事実や主張を1件加える。原本で確かめた内容だけを書く", false,
            json!({ "topic": text("トピックの番号"), "type": types, "reliability": levels, "source": text("情報源の番号"),
                    "title": text("題名"), "body": text("内容と、読むときの注意(md)"), "date": text("発表や出来事の日"),
                    "url": text("原本のURL") }),
            &["topic", "type", "reliability", "source", "title", "body", "date", "url"]),
        tool("add_speaker", "意見を言った人や団体を加える。先に search で調べ、もうあればそれを使う。党と、その党の議員個人は別の発言者にする", false,
            json!({ "title": text("名前。団体は正式な名前、人は氏名"),
                    "body": text("どんな人や団体か(短く)。立場や評価は書かない"), "url": text("その人や団体のページ。無ければ書かない") }), &["title"]),
        tool("add_opinion", "争点に、利用者ではない人や団体の意見を加える。本人や団体の発表で確かめたものだけを書く。同じ発言者が別の争点でも答えていれば、意見は争点ごとに別々に加え、発言者は同じ番号を使う", false,
            json!({ "issue": text("争点の番号。トピック全体への賛否なら、トピックの番号"), "speaker": text("発言者の番号。1つだけ。何人かの共同の発言なら、それぞれの意見に分ける"),
                    "title": text("問いへの答え(短く)。同じ答えの人や団体は同じ言葉にする"), "body": text("主な理由"),
                    "date": text("いつの発言か"), "refs": ids("根拠の番号") }), &["issue", "speaker", "title", "refs"]),
        tool("move_to_issue", "意見を、同じトピックの別の争点に移す", false,
            json!({ "ids": ids("移す意見の番号"), "issue": text("移す先の争点の番号") }), &["ids", "issue"]),
        tool("update", "ノードの題名、本文、項目を直す。自分の意見は直せない", false,
            json!({ "id": text("N001 など"), "title": text("題名"), "body": text("本文の全体(md)。一部だけでも全体を書く"),
                    "type": types, "reliability": levels, "next": text("次の動き"), "date": text("日付"), "url": text("URL") }), &["id"]),
        tool("link", "あるノードから、もうあるノードを参照する。同じ根拠をいくつかの意見で使うときは、写しを作らずにこれを使う。意見から発言者をつなぐと、前の発言者と入れ替わる", false,
            json!({ "from": text("指す側の番号"), "to": text("指される側の番号") }), &["from", "to"]),
        tool("unlink", "参照を外す。ノードは残る", false,
            json!({ "from": text("指す側の番号"), "to": text("指される側の番号") }), &["from", "to"]),
        tool("set_preference", "利用者の好み(話し方、長さ、見せ方)を1行残し、次の会話からも続ける。この先も続けてほしいと頼まれたときだけ使う", false,
            json!({ "text": text("残す好み。短い1文。消すときは空"), "replaces": text("直すか消す、いまの1行。加えるだけなら書かない") }), &["text"]),
        tool("save_my_opinion", "利用者自身の意見を、新しい版として保存する。利用者が自分の言葉で述べ、文面を確かめたときだけ使う", false,
            json!({ "issue": text("争点の番号。トピック全体への考えなら、トピックの番号"), "view": text("考え"), "reason": text("理由"), "doubt": text("迷っていること"),
                    "change": text("前回から変わったこと"), "refs": ids("根拠の番号"), "review": text("次に見直す日(2026-01-31の形)") }),
            &["issue", "view"]),
    ]
}

/// 道具の引数から、名前を挙げた項目だけを取り出す
fn fields(arguments: &Value, keys: &[&str]) -> BTreeMap<String, String> {
    keys.iter().filter_map(|k| Some((k.to_string(), arguments[k].as_str()?.to_string()))).collect()
}

fn list(arguments: &Value, key: &str) -> Vec<String> {
    arguments[key].as_array().into_iter().flatten().filter_map(|v| Some(v.as_str()?.to_string())).collect()
}

fn brief(node: &Node) -> Value {
    json!({ "id": node.id, "kind": node.kind, "title": node.title, "fixed": node.fixed, "fields": node.fields })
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
                query.limit = Some(query.limit.unwrap_or(40));
                let snapshot = store.snapshot()?;
                let hits = Index::new(&snapshot).search(&query);
                json!(hits.iter().filter_map(|id| snapshot.nodes.iter().find(|n| n.id == *id)).map(brief).collect::<Vec<_>>())
            }
            "get" => {
                let id = field(&arguments, "id")?;
                let snapshot = store.snapshot()?;
                let node = snapshot.nodes.iter().find(|n| n.id == id).ok_or(format!("ノード {id} がありません"))?;
                let to: Vec<Value> = snapshot.nodes.iter().filter(|n| node.refs.iter().any(|r| r.to == n.id)).map(brief).collect();
                let from = snapshot.nodes.iter().filter(|n| n.fixed.as_ref() == Some(&id) || n.refs.iter().any(|r| r.to == id));
                let highlights: Vec<_> = snapshot.highlights.iter().filter(|h| h.item == id).collect();
                json!({ "node": node, "refers_to": to, "referred_by": from.map(brief).collect::<Vec<_>>(), "highlights": highlights })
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
            "show" => {
                let view = field(&arguments, "view")?;
                let id = arguments["id"].as_str().unwrap_or_default();
                let node = || store.node(id);
                let known = match view.as_str() {
                    "tree" | "node" => node().is_ok(),
                    "original" => node().is_ok_and(|n| n.kind == INFO && n.fields.contains_key("url")),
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
            "offer" => {
                if list(&arguments, "options").len() < 2 {
                    return Err("候補を2つ以上書いてください".into());
                }
                json!("ボタンを出しました。利用者の返事を待ってください")
            }
            "get_profile" => {
                let text = store.profile()?;
                json!(if text.trim().is_empty() { "まだ聞いていません".into() } else { text })
            }
            "save_profile" => json!(format!("残しました\n\n{}", store.set_profile(&parse::<BTreeMap<String, String>>(arguments)?)?)),
            "get_candidates" => json!(store.candidates()?),
            "add_candidates" => {
                let replace = arguments["replace"].as_bool().unwrap_or_default();
                store.add_candidates(&parse::<Vec<Candidate>>(arguments["items"].clone())?, replace)?;
                json!("候補を並べました。show で candidates を開いてください")
            }
            "add_topic" => self.add(TOPIC, &arguments, &["next"], vec![], "parent")?,
            "add_basis" => {
                let mut info = fields(&arguments, &["type", "reliability", "date", "url"]);
                info.insert("retrieved".into(), today());
                self.insert(INFO, &arguments, info, vec![field(&arguments, "source")?], "topic")?
            }
            "add_source" => self.add(SOURCE, &arguments, &["url", "provides", "reliability", "category"], vec![], "parent")?,
            "add_speaker" => self.add(SPEAKER, &arguments, &["url"], vec![], "parent")?,
            "add_opinion" => {
                let mut refs = vec![field(&arguments, "speaker")?];
                refs.extend(list(&arguments, "refs"));
                self.add(OPINION, &arguments, &["date"], refs, "issue")?
            }
            "add_issue" => self.add(ISSUE, &arguments, &[], list(&arguments, "refs"), "topic")?,
            "move_to_issue" => {
                store.move_to_issue(&list(&arguments, "ids"), &field(&arguments, "issue")?)?;
                json!("移しました")
            }
            "update" => {
                let part = |key: &str| arguments[key].as_str().map(String::from);
                let fields = fields(&arguments, &["type", "reliability", "next", "date", "url"]);
                let patch = NodePatch { title: part("title"), body: part("body"), fields, ..Default::default() };
                store.update_node(&field(&arguments, "id")?, &patch)?;
                json!("直しました")
            }
            "link" => {
                store.link(&field(&arguments, "from")?, &field(&arguments, "to")?)?;
                json!("つなぎました")
            }
            "unlink" => {
                store.unlink(&field(&arguments, "from")?, &field(&arguments, "to")?)?;
                json!("外しました")
            }
            "set_preference" => {
                let part = |key: &str| arguments[key].as_str().unwrap_or_default();
                json!(format!("好みを残しました。いまの会話でも、次の内容に従ってください。\n\n{}", store.set_preference(part("text"), part("replaces"))?))
            }
            "save_my_opinion" => json!({ "id": store.add_opinion(&parse(arguments)?)? }),
            _ => return Err(format!("知らない道具です: {name}")),
        })
    }

    fn add(&self, kind: &str, arguments: &Value, keys: &[&str], refs: Vec<String>, parent: &str) -> Result<Value> {
        self.insert(kind, arguments, fields(arguments, keys), refs, parent)
    }

    fn insert(&self, kind: &str, arguments: &Value, fields: BTreeMap<String, String>, refs: Vec<String>, parent: &str) -> Result<Value> {
        let part = |key: &str| arguments[key].as_str().unwrap_or_default().to_string();
        let parent = Some(part(parent)).filter(|p| !p.is_empty());
        let id = self.store.add_node(&NewNode { kind: kind.into(), title: part("title"), body: part("body"), fields, refs, parent })?;
        Ok(json!({ "id": id }))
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
